//! The pinentry program: serves gpg-agent's lines and shows the card when one asks for it. The card
//! on screen is `alpheus_card::screen::shell`; this is its driver.
//!
//! Until a line asks for a card, the lines are read and answered one by one, blocking, with no
//! Wayland connection at all. The first `GETPIN`, `CONFIRM` or `MESSAGE` connects; when no
//! compositor answers (a stale `WAYLAND_DISPLAY` in the agent) the card is cancelled at once and the
//! lines go on. Once connected, one calloop loop holds the Wayland connection, stdin, the card's
//! deadline while a card is asked (a calloop timer armed then and removed with the answer) and the
//! card's turn while another alpheus card is up (held while the card is mapped). One card per run:
//! a retry (`SETERROR` then `GETPIN`) updates the card on screen. Cancel and timeout unmap it; an
//! answered card stays up for `GRACE` (3 s, a second one-shot timer) waiting for a retry, then
//! hides, or at once on Escape. Stdin closed or `BYE`: exit 0 at once (a card still asked is
//! cancelled first on `BYE`).
//!
//! Never:
//! - write the PIN through a `String`: the `D` line is built in a `Secret` (`data_line`) and written
//!   from it in one call, unbuffered;
//! - log anything gpg-agent sends (`log` takes fixed words);
//! - start a thread or a timer but `ask_turn`'s waiter, the asked card's deadline and the answered
//!   card's grace, both one-shot.
//!
//! See: docs/features/keyring-prompt.md.

use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::{AsFd, OwnedFd};
use std::time::Duration;

use alpheus_card::card::body::Body;
use alpheus_card::card::text::plain;
use alpheus_card::card::view::View;
use alpheus_card::input::action::Action;
use alpheus_card::input::field::Field;
use alpheus_card::input::field::echo::Echo;
use alpheus_card::input::field::notice::Notice;
use alpheus_card::input::field::stage::Stage;
use alpheus_card::input::key::Key;
use alpheus_card::screen::ask::Ask;
use alpheus_card::screen::driver::Driver;
use alpheus_card::screen::next::Next;
use alpheus_card::screen::shell::{self, EXIT_FAILED, Shell};
use alpheus_card::screen::turn::{Turn, ask_turn};
use alpheus_card::screen::unavailable::Unavailable;
use alpheus_card::secret::Secret;
use alpheus_common::theme::mode_file::runtime_from;
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{EventLoop, Interest, LoopHandle, Mode, PostAction, RegistrationToken, channel};

use crate::assuan::{MAX_LINE, escape_into};
use crate::log::log;
use crate::session::{CardAsk, ERR_LINE_TOO_LONG, Session, Step, Texts};

/// The layer namespace of the card and its scrims.
pub const NAMESPACE: &str = "alpheus-pinentry";
/// pinentry's cancel (`GPG_ERR_CANCELED` from the pinentry source).
pub const ERR_CANCELLED: &str = "ERR 83886179 Operation cancelled";
/// pinentry's timeout (`GPG_ERR_TIMEOUT`).
pub const ERR_TIMEOUT: &str = "ERR 83886142 Timeout";
/// An answer too long for its escaped `D` line (`GPG_ERR_TOO_LARGE`).
pub const ERR_TOO_LARGE: &str = "ERR 83886147 Too large";
/// The title when gpg-agent sends none (the polkit card's words).
pub const DEFAULT_TITLE: &str = "\u{f023} Authentication required";
const DEFAULT_PROMPT: &str = "PIN:";
const DEFAULT_REPEAT: &str = "Repeat:";
const DEFAULT_MISMATCH: &str = "The two entries differ";
/// How long an answered card stays up for a retry (`SETERROR` then `GETPIN` updates it in place).
/// The card holds the keyboard: a gpg-agent that stalls after the answer (a hung card reader) must
/// not keep it, so the card hides after this, or at once on Escape (ruling R7).
pub const GRACE: Duration = Duration::from_secs(3);
/// Bytes read from stdin at a time.
const READ: usize = 1024;

/// What the line reader has for the session.
pub enum Got {
    Line(String),
    /// A line past `MAX_LINE`, dropped up to its end.
    TooLong,
}

/// gpg-agent's lines as they come, split at `\n` (a `\r` before it dropped). Holds at most
/// `MAX_LINE` bytes and one read: a longer line is dropped as it is read, and bytes past that bound
/// (lines arriving while a card is asked) are dropped.
#[derive(Default)]
pub struct Lines {
    buf: Vec<u8>,
    /// The line in progress passed `MAX_LINE`: it is dropped up to its end.
    skipping: bool,
}

impl Lines {
    /// One read from `r` into the buffer; 0 at the end of the input.
    pub fn fill(&mut self, r: &mut impl Read) -> io::Result<usize> {
        let mut chunk = [0u8; READ];
        let n = loop {
            match r.read(&mut chunk) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                other => break other?,
            }
        };
        // Lines are held, not served, while a card is asked: past one line and one read, what a
        // peer keeps writing is dropped rather than kept (Assuan sends nothing before the answer).
        let room = (MAX_LINE + READ).saturating_sub(self.buf.len());
        self.buf.extend_from_slice(&chunk[..n.min(room)]);
        Ok(n)
    }

    /// The next whole line, if one is held.
    pub fn next_line(&mut self) -> Option<Got> {
        let Some(end) = self.buf.iter().position(|&b| b == b'\n') else {
            if self.buf.len() > MAX_LINE {
                self.buf.clear();
                self.skipping = true;
            }
            return None;
        };
        let mut line: Vec<u8> = self.buf.drain(..=end).collect();
        line.pop();
        if line.last() == Some(&b'\r') {
            line.pop();
        }
        if std::mem::take(&mut self.skipping) || line.len() > MAX_LINE {
            return Some(Got::TooLong);
        }
        Some(Got::Line(String::from_utf8(line).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())))
    }

    /// Whether the next whole line is `BYE`: gpg-agent ending the run while a card is asked.
    pub fn bye_next(&self) -> bool {
        let Some(end) = self.buf.iter().position(|&b| b == b'\n') else { return false };
        let line = self.buf[..end].strip_suffix(b"\r").unwrap_or(&self.buf[..end]);
        !self.skipping && line.eq_ignore_ascii_case(b"BYE")
    }

    /// Bytes held: a line in progress, or lines not served yet.
    pub fn held(&self) -> usize {
        self.buf.len()
    }
}

/// `D <escaped answer>\n`, built in a locked buffer; None when it does not fit.
pub fn data_line(answer: &[u8]) -> Option<Secret> {
    let mut line = Secret::new();
    let built = line.push('D') && line.push(' ') && escape_into(answer, &mut line) && line.push('\n');
    built.then_some(line)
}

/// The key hints: Enter for the OK button, Escape for Cancel (none on a one-button card).
pub fn keys(texts: &Texts, ask: CardAsk) -> String {
    let ok = plain(texts.ok.as_deref().unwrap_or("OK"));
    if ask == (CardAsk::Confirm { one_button: true }) {
        return format!("⏎ {ok}");
    }
    let cancel = plain(texts.cancel.as_deref().unwrap_or("Cancel"));
    format!("⏎ {ok}  Esc {cancel}")
}

/// A prompt as the field shows it: gpg-agent's (or `PIN:`), a space before what is typed.
pub fn prompt_of(text: &str) -> String {
    let text = if text.is_empty() { DEFAULT_PROMPT } else { text };
    if text.ends_with(char::is_whitespace) { text.to_string() } else { format!("{text} ") }
}

pub fn title_of(texts: &Texts) -> &str {
    if texts.title.is_empty() { DEFAULT_TITLE } else { &texts.title }
}

/// Writes `line` and its end; false when gpg-agent has gone.
fn send(out: &mut File, line: &str) -> bool {
    writeln!(out, "{line}").is_ok()
}

/// What follows a step.
enum Then {
    Serve,
    Card(CardAsk),
    Exit,
}

/// Writes the answer of a step that needs no card.
fn reply(step: Step, out: &mut File) -> Then {
    let sent = match step {
        Step::Reply(line) => send(out, line),
        // flavor, version, pid: nothing to escape.
        Step::Info(info) => send(out, &format!("D {info}")) && send(out, "OK"),
        Step::Quiet => true,
        Step::Bye => {
            let _ = send(out, "OK");
            return Then::Exit;
        }
        Step::Card(ask) => return Then::Card(ask),
    };
    if sent { Then::Serve } else { Then::Exit }
}

fn step_of(session: &mut Session, got: Got) -> Step {
    match got {
        Got::Line(line) => session.line(&line),
        Got::TooLong => Step::Reply(ERR_LINE_TOO_LONG),
    }
}

pub struct Pinentry {
    session: Session,
    lines: Lines,
    /// gpg-agent's pipes; set once the shell is connected.
    input: Option<File>,
    out: Option<File>,
    handle: Option<LoopHandle<'static, Shell<Pinentry>>>,
    /// The card being answered; None between cards.
    asking: Option<CardAsk>,
    /// The kind of card on screen, kept between cards.
    shown: CardAsk,
    /// The asked card's deadline.
    deadline: Option<RegistrationToken>,
    /// An answered card's grace (`GRACE`), while it waits for a retry.
    grace: Option<RegistrationToken>,
    /// Held while the card is mapped: no other alpheus card shows meanwhile. Let go when the card
    /// is hidden, asked again for the next card.
    turn: Option<Turn>,
    /// The turn came (or could not be asked for): the card may show.
    may_show: bool,
    /// The source of a wait for the turn under way.
    waiting: Option<RegistrationToken>,
    /// Counts the asks for the turn: a turn or a closing from an older ask is dropped.
    turn_asks: u64,
    title: String,
    keys: String,
    /// The run is over with this code (`BYE`, end of input, gpg-agent gone).
    done: Option<i32>,
}

impl Pinentry {
    fn new() -> Pinentry {
        Pinentry {
            session: Session::default(),
            lines: Lines::default(),
            input: None,
            out: None,
            handle: None,
            asking: None,
            shown: CardAsk::Pin,
            deadline: None,
            grace: None,
            turn: None,
            may_show: false,
            waiting: None,
            turn_asks: 0,
            title: String::new(),
            keys: String::new(),
            done: None,
        }
    }

    /// Writes `line`; gpg-agent gone ends the run.
    fn send(&mut self, line: &str) {
        if !self.out.as_mut().is_some_and(|out| send(out, line)) {
            self.done = Some(0);
        }
    }

    /// The asked card's answer is written: drop its deadline, forget its texts, serve what came
    /// meanwhile once this dispatch returns.
    fn end_ask(&mut self, field: &mut Field) {
        self.asking = None;
        self.session.answered();
        field.reset();
        field.clear_notice();
        if let (Some(token), Some(handle)) = (self.deadline.take(), &self.handle) {
            handle.remove(token);
        }
        if let Some(handle) = &self.handle {
            handle.insert_idle(pump);
        }
    }

    /// `S PIN_REPEATED` after a repeated new PIN, the `D` line (none for an empty answer), `OK`.
    fn send_pin(&mut self, field: &Field) {
        let Some(line) = data_line(field.secret()) else { return self.send(ERR_TOO_LARGE) };
        if field.stage() == Stage::NewRepeat {
            self.send("S PIN_REPEATED");
        }
        if !field.secret().is_empty() && self.done.is_none() && !self.out.as_mut().is_some_and(|out| out.write_all(line.bytes()).is_ok()) {
            self.done = Some(0);
        }
        self.send("OK");
    }

    /// The field, the notice and the labels for `ask`.
    fn prepare(&mut self, ask: CardAsk, field: &mut Field) {
        let texts = &self.session.texts;
        self.title = title_of(texts).to_string();
        self.keys = keys(texts, ask);
        field.reset();
        match &texts.error {
            Some(error) => field.notice(Notice::Error(error.clone())),
            None => field.clear_notice(),
        }
        if ask == CardAsk::Pin {
            match &texts.repeat {
                Some(repeat) => field.ask_new(prompt_of(&texts.prompt), prompt_of(if repeat.is_empty() { DEFAULT_REPEAT } else { repeat })),
                None => field.ask(prompt_of(&texts.prompt), Echo::Hidden),
            }
        }
        self.asking = Some(ask);
        self.shown = ask;
    }

    /// The card was answered and stays up for `GRACE`, for a retry; false when its timer could not
    /// be armed (the card is then hidden at once).
    fn arm_grace(&mut self) -> bool {
        self.drop_grace();
        let Some(handle) = &self.handle else { return false };
        let inserted = handle.insert_source(Timer::from_duration(GRACE), |_, _, shell: &mut Shell<Pinentry>| {
            on_grace(shell);
            TimeoutAction::Drop
        });
        self.grace = inserted.ok();
        self.grace.is_some()
    }

    fn drop_grace(&mut self) {
        if let (Some(token), Some(handle)) = (self.grace.take(), &self.handle) {
            handle.remove(token);
        }
    }

    /// After an answer the card waits for a retry, or hides when its grace cannot be armed.
    fn answered(&mut self) -> Next {
        if self.arm_grace() {
            Next::Redraw
        } else {
            self.unmap();
            Next::Hide
        }
    }

    /// The card is about to be hidden: let go of the turn (or stop waiting for it).
    fn unmap(&mut self) {
        self.drop_grace();
        self.turn = None;
        self.may_show = false;
        self.turn_asks += 1;
        if let (Some(token), Some(handle)) = (self.waiting.take(), &self.handle) {
            // Dropping the channel's receiver: the waiter lets go of a turn it gets.
            handle.remove(token);
        }
    }

    fn after(&self, next: Next) -> Next {
        match self.done {
            Some(code) => Next::Exit(code),
            None => next,
        }
    }
}

impl Driver for Pinentry {
    fn view<'a>(&'a self, field: &'a Field) -> View<'a> {
        View {
            title: &self.title,
            message: &self.session.texts.desc,
            users: &[],
            chosen: 0,
            notice: field.notice_ref(),
            body: match self.shown {
                CardAsk::Pin => Body::Field(field.view()),
                CardAsk::Confirm { .. } => Body::Confirm,
            },
            keys: &self.keys,
        }
    }

    /// Between cards (an answered card in its grace) Escape hides the card, other keys do nothing.
    fn key(&mut self, key: &Key, _: &mut Field) -> Option<Next> {
        if self.asking.is_some() {
            return None;
        }
        if matches!(key, Key::Escape) {
            self.unmap();
            return Some(Next::Hide);
        }
        Some(Next::Stay)
    }

    fn action(&mut self, action: Action, field: &mut Field) -> Next {
        let Some(ask) = self.asking else {
            // Nothing asked: only the compositor closing the answered card means anything.
            if action == Action::Cancel {
                self.unmap();
                return Next::Hide;
            }
            return Next::Stay;
        };
        let next = match (ask, action) {
            (_, Action::None | Action::NextUser) => Next::Stay,
            (_, Action::Redraw) => Next::Redraw,
            (_, Action::Mismatch) => {
                let text = self.session.texts.repeat_error.clone().unwrap_or_else(|| DEFAULT_MISMATCH.to_string());
                field.notice(Notice::Error(text));
                Next::Redraw
            }
            // A one-button card is dismissed, whatever the key.
            (CardAsk::Confirm { one_button: true }, Action::Submit | Action::Cancel) | (CardAsk::Confirm { .. }, Action::Submit) => {
                self.send("OK");
                self.end_ask(field);
                self.answered()
            }
            (_, Action::Cancel) => {
                self.send(ERR_CANCELLED);
                self.end_ask(field);
                self.unmap();
                Next::Hide
            }
            (CardAsk::Pin, Action::Submit) => {
                self.send_pin(field);
                field.submitted();
                self.end_ask(field);
                self.answered()
            }
        };
        self.after(next)
    }
}

/// The connection to a compositor, made with the driver it will carry.
pub type Connected = (EventLoop<'static, Shell<Pinentry>>, Shell<Pinentry>);

/// Serves gpg-agent's lines from `input`, answers on `output`, and returns the exit code. `connect`
/// is called at the first card (and again at the next one while it fails).
pub fn serve(input: OwnedFd, output: OwnedFd, mut connect: impl FnMut(Pinentry) -> Result<Connected, Unavailable>) -> i32 {
    let (mut input, mut out) = (File::from(input), File::from(output));
    let mut session = Session::default();
    let mut lines = Lines::default();
    if !send(&mut out, Session::greeting()) {
        return 0;
    }
    loop {
        let Some(got) = lines.next_line() else {
            match lines.fill(&mut input) {
                Ok(0) | Err(_) => return 0,
                Ok(_) => continue,
            }
        };
        let ask = match reply(step_of(&mut session, got), &mut out) {
            Then::Serve => continue,
            Then::Exit => return 0,
            Then::Card(ask) => ask,
        };
        let Ok((event_loop, mut shell)) = connect(Pinentry::new()) else {
            session.answered();
            if !send(&mut out, ERR_CANCELLED) {
                return 0;
            }
            continue;
        };
        let driver = &mut shell.driver;
        driver.session = session;
        driver.lines = lines;
        driver.handle = Some(event_loop.handle());
        let source = input.as_fd().try_clone_to_owned();
        driver.input = Some(input);
        driver.out = Some(out);
        let Ok(source) = source else {
            log("no input source");
            return EXIT_FAILED;
        };
        let inserted = event_loop.handle().insert_source(Generic::new(source, Interest::READ, Mode::Level), |_, _, shell| {
            on_input(shell);
            Ok(if shell.driver.done.is_some() { PostAction::Remove } else { PostAction::Continue })
        });
        if inserted.is_err() {
            log("no input source");
            return EXIT_FAILED;
        }
        begin(&mut shell, ask);
        return shell::run(event_loop, shell);
    }
}

/// The program on its own stdin and stdout.
pub fn run() -> i32 {
    let (Ok(input), Ok(output)) = (io::stdin().as_fd().try_clone_to_owned(), io::stdout().as_fd().try_clone_to_owned()) else {
        log("no standard streams");
        return EXIT_FAILED;
    };
    serve(input, output, |pinentry| shell::connect(pinentry, NAMESPACE))
}

/// Ends the run with `code` once this dispatch returns.
fn finish(shell: &mut Shell<Pinentry>, code: i32) {
    shell.driver.done = Some(code);
    shell.exit(code);
}

/// Stdin is readable: read what came and serve it; its end ends the run.
fn on_input(shell: &mut Shell<Pinentry>) {
    let driver = &mut shell.driver;
    let read = match driver.input.as_mut() {
        Some(input) => driver.lines.fill(input),
        None => Ok(0),
    };
    match read {
        Ok(0) | Err(_) => finish(shell, 0),
        Ok(_) => pump(shell),
    }
}

/// Serves the lines held, up to the next card or the end.
fn pump(shell: &mut Shell<Pinentry>) {
    loop {
        if let Some(code) = shell.driver.done {
            return finish(shell, code);
        }
        if shell.driver.asking.is_some() {
            // A command waits for the card's answer, but for BYE: the card is cancelled, then served.
            if !shell.driver.lines.bye_next() {
                return;
            }
            let Shell { driver, field, .. } = shell;
            driver.send(ERR_CANCELLED);
            driver.end_ask(field);
            driver.unmap();
            shell.hide();
            continue;
        }
        let driver = &mut shell.driver;
        let Some(got) = driver.lines.next_line() else { return };
        let step = step_of(&mut driver.session, got);
        let Some(out) = driver.out.as_mut() else { return finish(shell, 0) };
        match reply(step, out) {
            Then::Serve => {}
            Then::Exit => return finish(shell, 0),
            Then::Card(ask) => begin(shell, ask),
        }
    }
}

/// A card is asked: set it up, arm its deadline, and show it (or update the one on screen) once
/// the turn is ours.
fn begin(shell: &mut Shell<Pinentry>, ask: CardAsk) {
    let Shell { driver, field, .. } = shell;
    driver.drop_grace();
    driver.prepare(ask, field);
    let timer = Timer::from_duration(driver.session.deadline());
    let inserted = driver.handle.as_ref().map(|h| {
        h.insert_source(timer, |_, _, shell: &mut Shell<Pinentry>| {
            on_deadline(shell);
            TimeoutAction::Drop
        })
    });
    match inserted {
        Some(Ok(token)) => driver.deadline = Some(token),
        // Without its deadline a card could wait forever: it is not shown.
        _ => {
            log("no deadline");
            driver.send(ERR_CANCELLED);
            let Shell { driver, field, .. } = shell;
            driver.end_ask(field);
            return;
        }
    }
    if shell.driver.may_show {
        if shell.shown() {
            shell.rearm();
            shell.redraw();
        } else {
            shell.show();
        }
    } else if shell.driver.waiting.is_none() {
        ask_for_turn(shell);
    }
}

/// The asked card's time is up.
fn on_deadline(shell: &mut Shell<Pinentry>) {
    let Shell { driver, field, .. } = shell;
    driver.deadline = None;
    if driver.asking.is_none() {
        return;
    }
    driver.send(ERR_TIMEOUT);
    driver.end_ask(field);
    driver.unmap();
    shell.hide();
}

/// An answered card's grace ended with no retry: it hides.
fn on_grace(shell: &mut Shell<Pinentry>) {
    shell.driver.grace = None;
    if shell.driver.asking.is_none() {
        shell.driver.unmap();
        shell.hide();
    }
}

/// Asks for the card's turn; a turn that cannot be asked for does not keep the card from showing.
fn ask_for_turn(shell: &mut Shell<Pinentry>) {
    let Some(handle) = shell.driver.handle.clone() else { return };
    let ask = shell.driver.turn_asks;
    match runtime_from(|k| std::env::var_os(k)).map(|dir| ask_turn(&dir)) {
        Some(Ok(Ask::Now(turn))) => turn_came(shell, ask, Some(turn)),
        Some(Ok(Ask::Later(channel))) => {
            let inserted = handle.insert_source(channel, move |event, _, shell: &mut Shell<Pinentry>| match event {
                channel::Event::Msg(turn) => turn_came(shell, ask, Some(turn)),
                // The waiter failed without a turn (after a turn, its closing is stale).
                channel::Event::Closed => {
                    if shell.driver.turn_asks == ask {
                        log("no card turn");
                    }
                    turn_came(shell, ask, None);
                }
            });
            match inserted {
                Ok(token) => shell.driver.waiting = Some(token),
                Err(_) => {
                    log("no card turn");
                    turn_came(shell, ask, None);
                }
            }
        }
        _ => {
            log("no card turn");
            turn_came(shell, ask, None);
        }
    }
}

/// The turn of ask number `ask` came (None: it could not be had, the card shows anyway). A card
/// asked meanwhile shows now; with no card asked any more the turn goes at once.
fn turn_came(shell: &mut Shell<Pinentry>, ask: u64, turn: Option<Turn>) {
    let driver = &mut shell.driver;
    if driver.turn_asks != ask {
        return;
    }
    // This ask is answered: its channel's closing, which follows, is stale, and the channel leaves
    // the loop once this dispatch is over (not from inside its own callback).
    driver.turn_asks += 1;
    if let (Some(token), Some(handle)) = (driver.waiting.take(), &driver.handle) {
        let remover = handle.clone();
        handle.insert_idle(move |_| remover.remove(token));
    }
    if driver.asking.is_none() {
        return;
    }
    driver.turn = turn;
    driver.may_show = true;
    if !shell.shown() {
        shell.show();
    }
}

#[cfg(test)]
mod tests;
