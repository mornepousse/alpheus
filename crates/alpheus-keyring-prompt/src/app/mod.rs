//! The keyring prompt program: started by D-Bus for gcr's prompter names, it serves the calls
//! (`bus`), steps the prompter (`prompter`) and shows the card (`alpheus_card::screen::shell`, this is its
//! driver), then exits once nobody has called for `IDLE`.
//!
//! Until a prompt asks for a card there is no Wayland connection: the bus is served by a blocking
//! `poll` whose only timeout is the idle exit. The first card connects; when no compositor answers
//! the prompt is answered "no" at once and the program serves on. Once connected, one calloop loop
//! holds the Wayland connection, the bus, and three one-shot timers: the asked card's deadline
//! (`LIMIT` from the `PerformPrompt`'s arrival), an answered card's grace (`GRACE`, waiting for a
//! retry with a warning, Escape hides it sooner) and the idle exit (`IDLE`, armed when the queue
//! empties, cancelled by the next `BeginPrompting`). One card for the whole run: a retry updates
//! the card on screen; while the card is mapped it holds the alpheus card's turn, let go when it
//! hides.
//!
//! The bus contract (`bus`): every call `read` returns is stepped and written before anything else
//! is written, and after every `write` the bus is read again until it returns nothing
//! (`Keyring::drain`).
//!
//! Never:
//! - copy the typed password: it goes from the field straight into the exchange (`Keyring::answer`);
//! - log anything a caller sends (`log` takes fixed words);
//! - start a thread or a timer but `ask_turn`'s waiter (at most one) and the three one-shot timers.
//!
//! See: docs/features/keyring-prompt.md.

use std::os::fd::BorrowedFd;
use std::time::{Duration, Instant};

use alpheus_card::card::body::Body;
use alpheus_card::card::text::plain;
use alpheus_card::card::view::View;
use alpheus_card::input::action::Action;
use alpheus_card::input::field::Field;
use alpheus_card::input::field::echo::Echo;
use alpheus_card::input::field::notice::Notice;
use alpheus_card::input::key::Key;
use alpheus_card::screen::ask::Ask;
use alpheus_card::screen::body_kind::BodyKind;
use alpheus_card::screen::driver::Driver;
use alpheus_card::screen::next::Next;
use alpheus_card::screen::shell::{self, EXIT_FAILED, Shell};
use alpheus_card::screen::turn::{Turn, ask_turn};
use alpheus_common::theme::mode_file::runtime_from;
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{EventLoop, Interest, LoopHandle, Mode, PostAction, RegistrationToken, channel};

use crate::bus::{Bus, ConnectError};
use crate::log::log;
use crate::prompter::{Answer, In, Kind, Out, Prompter};
use crate::props::Props;

/// The layer namespace of the card and its scrims.
pub const NAMESPACE: &str = "alpheus-keyring-prompt";
/// The title when the caller sends no `message`.
pub const DEFAULT_TITLE: &str = "Unlock";
/// gcr's own labels when the caller sends none.
const DEFAULT_CONTINUE: &str = "Continue";
const DEFAULT_CANCEL: &str = "Cancel";
/// The field's prompts: gcr's dialog words.
pub const PASSWORD_PROMPT: &str = "Password: ";
pub const CONFIRM_PROMPT: &str = "Confirm: ";
pub const MISMATCH: &str = "Passwords do not match";
/// A prompt not answered this long after its `PerformPrompt` is answered "no", screen locked or not.
pub const LIMIT: Duration = Duration::from_secs(5 * 60);
/// How long the prompter stays with nobody calling before it exits; gnome-keyring calls again
/// within milliseconds when a password was wrong, so a few seconds keep the card's process.
pub const IDLE: Duration = Duration::from_secs(5);
/// How long an answered card stays up for a retry (ruling R7, as the pinentry).
pub const GRACE: Duration = Duration::from_secs(3);
/// The limit in milliseconds, for the headless tests; read by debug builds only (ruling R2).
const LIMIT_VAR: &str = "ALPHEUS_TEST_KEYRING_LIMIT_MS";

/// `LIMIT`, or the test override in a debug build (at most `LIMIT`); a release build ignores it.
pub fn limit_of(var: Option<&str>) -> Duration {
    #[cfg(debug_assertions)]
    if let Some(ms) = var.and_then(|v| v.parse().ok()) {
        // Shortens only, so `Instant::now() + limit` cannot overflow.
        return Duration::from_millis(ms).min(LIMIT);
    }
    let _ = var;
    LIMIT
}

/// The bus as the program uses it; a fake in the tests.
pub trait Wire {
    fn read(&mut self) -> Vec<In>;
    fn write(&mut self, out: &[Out]);
}

impl Wire for Bus {
    fn read(&mut self) -> Vec<In> {
        Bus::read(self)
    }

    fn write(&mut self, out: &[Out]) {
        Bus::write(self, out);
    }
}

/// What a step asks of the program, beyond the bus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Show,
    Update,
    Hide,
    /// The asked card's deadline, at this instant.
    Arm(Instant),
    Disarm,
    /// The queue is empty: arm the idle exit.
    Idle,
    /// A caller began: cancel the idle exit.
    Busy,
}

/// The prompter and its bus, kept to the bus contract.
pub struct Keyring<W: Wire> {
    pub prompter: Prompter,
    pub wire: W,
    limit: Duration,
}

impl<W: Wire> Keyring<W> {
    pub fn new(wire: W, limit: Duration) -> Keyring<W> {
        Keyring { prompter: Prompter::new(), wire, limit }
    }

    /// Reads the bus until it holds nothing, each call stepped and written in order.
    pub fn drain(&mut self, effects: &mut Vec<Effect>) {
        loop {
            let ins = self.wire.read();
            if ins.is_empty() {
                return;
            }
            let deadline = Instant::now() + self.limit;
            for input in ins {
                if matches!(input, In::Begin(_)) {
                    effects.push(Effect::Busy);
                }
                let outs = self.prompter.step(input, None);
                self.wire.write(&outs);
                effects_of(&outs, deadline, effects);
            }
        }
    }

    /// The card's answer or the deadline (`secret`: the typed password, lent by the field), then
    /// what the write pulled in.
    pub fn answer(&mut self, input: In, secret: Option<&[u8]>, effects: &mut Vec<Effect>) {
        let deadline = Instant::now() + self.limit;
        let outs = self.prompter.step(input, secret);
        self.wire.write(&outs);
        effects_of(&outs, deadline, effects);
        self.drain(effects);
    }

    /// Nothing active, so nobody waiting either.
    fn idle(&self) -> bool {
        self.prompter.props().is_none()
    }
}

fn effects_of(outs: &[Out], deadline: Instant, effects: &mut Vec<Effect>) {
    effects.extend(outs.iter().filter_map(|o| match o {
        Out::ShowCard => Some(Effect::Show),
        Out::UpdateCard => Some(Effect::Update),
        Out::HideCard => Some(Effect::Hide),
        Out::ArmDeadline => Some(Effect::Arm(deadline)),
        Out::DisarmDeadline => Some(Effect::Disarm),
        Out::Idle => Some(Effect::Idle),
        Out::Ready { .. } | Out::Done(_) | Out::Error { .. } => None,
    }));
}

/// What the program keeps before its first card: the idle exit, and the card a step asked for.
pub struct Before {
    pub idle_at: Option<Instant>,
    pub deadline_at: Option<Instant>,
    pub card: bool,
}

impl Before {
    /// Started by the bus for a call on its way; with none coming, the program exits after `IDLE`.
    pub fn new(now: Instant) -> Before {
        Before { idle_at: Some(now + IDLE), deadline_at: None, card: false }
    }

    pub fn apply(&mut self, effect: Effect, now: Instant) {
        match effect {
            Effect::Show | Effect::Update => self.card = true,
            Effect::Hide => self.card = false,
            Effect::Arm(at) => self.deadline_at = Some(at),
            Effect::Disarm => self.deadline_at = None,
            Effect::Idle => self.idle_at = Some(now + IDLE),
            Effect::Busy => self.idle_at = None,
        }
    }
}

pub fn title_of(props: &Props) -> &str {
    props.message.as_deref().unwrap_or(DEFAULT_TITLE)
}

/// The key hints: Enter for the caller's continue label, Escape for its cancel label.
pub fn keys_of(props: &Props) -> String {
    let ok = plain(props.continue_label.as_deref().unwrap_or(DEFAULT_CONTINUE));
    let cancel = plain(props.cancel_label.as_deref().unwrap_or(DEFAULT_CANCEL));
    format!("⏎ {ok}  Esc {cancel}")
}

pub struct App<W: Wire + 'static> {
    /// Set once the shell is connected.
    keyring: Option<Keyring<W>>,
    handle: Option<LoopHandle<'static, Shell<App<W>>>>,
    /// Steps' effects not applied yet; applied by `settle`, which needs the whole shell.
    effects: Vec<Effect>,
    title: String,
    message: String,
    keys: String,
    body: BodyKind,
    deadline: Option<RegistrationToken>,
    grace: Option<RegistrationToken>,
    idle: Option<RegistrationToken>,
    /// A card is wanted on screen: shown, or waiting for its turn.
    wanted: bool,
    /// Held while the card is mapped: no other alpheus card shows meanwhile.
    turn: Option<Turn>,
    /// The turn came (or could not be asked for): the card may show.
    may_show: bool,
    /// The channel of a waiter for the turn under way; a turn it brings when no card is wanted is
    /// let go. One waiter at most: a card wanted again meanwhile takes the turn it brings. Removed
    /// from the loop once it answered.
    waiting: Option<RegistrationToken>,
    /// Counts the waiters: a closing from an older one is stale.
    turn_asks: u64,
}

impl<W: Wire + 'static> App<W> {
    fn new() -> App<W> {
        App {
            keyring: None,
            handle: None,
            effects: Vec::new(),
            title: String::new(),
            message: String::new(),
            keys: String::new(),
            body: BodyKind::Field,
            deadline: None,
            grace: None,
            idle: None,
            wanted: false,
            turn: None,
            may_show: false,
            waiting: None,
            turn_asks: 0,
        }
    }

    fn asking(&self) -> Option<Kind> {
        self.keyring.as_ref().and_then(|k| k.prompter.asking())
    }

    /// The card's answer, or the deadline; its effects are applied once this dispatch returns.
    fn answer(&mut self, input: In, secret: Option<&[u8]>) {
        let Some(keyring) = self.keyring.as_mut() else { return };
        keyring.answer(input, secret, &mut self.effects);
        if let Some(handle) = &self.handle {
            handle.insert_idle(|shell| settle(shell));
        }
    }

    /// The texts, the field and the notice of the prompt asked now.
    fn prepare(&mut self, field: &mut Field) {
        let Some(keyring) = &self.keyring else { return };
        let kind = keyring.prompter.asking();
        let Some(props) = keyring.prompter.props() else { return };
        self.title = title_of(props).to_owned();
        self.message = props.description.clone().unwrap_or_default();
        self.keys = keys_of(props);
        field.reset();
        match &props.warning {
            Some(warning) => field.notice(Notice::Error(warning.clone())),
            None => field.clear_notice(),
        }
        self.body = if kind == Some(Kind::Confirm) { BodyKind::Confirm } else { BodyKind::Field };
        if kind == Some(Kind::Password) {
            if props.password_new {
                field.ask_new(PASSWORD_PROMPT.to_owned(), CONFIRM_PROMPT.to_owned());
            } else {
                field.ask(PASSWORD_PROMPT.to_owned(), Echo::Hidden);
            }
        }
    }

    /// An answered card stays up for `GRACE`; false when its timer could not be armed.
    fn arm_grace(&mut self) -> bool {
        self.remove(Token::Grace);
        let Some(handle) = &self.handle else { return false };
        let inserted = handle.insert_source(Timer::from_duration(GRACE), |_, _, shell: &mut Shell<App<W>>| {
            shell.driver.grace = None;
            if shell.driver.asking().is_none() {
                shell.driver.unmap();
                shell.hide();
            }
            TimeoutAction::Drop
        });
        self.grace = inserted.ok();
        self.grace.is_some()
    }

    fn remove(&mut self, which: Token) {
        let token = match which {
            Token::Deadline => self.deadline.take(),
            Token::Grace => self.grace.take(),
            Token::Idle => self.idle.take(),
        };
        if let (Some(token), Some(handle)) = (token, &self.handle) {
            handle.remove(token);
        }
    }

    /// The card is about to be hidden: let go of the turn; a waiter under way lets go of its own.
    fn unmap(&mut self) {
        self.remove(Token::Grace);
        self.wanted = false;
        self.turn = None;
        self.may_show = false;
    }
}

#[derive(Clone, Copy)]
enum Token {
    Deadline,
    Grace,
    Idle,
}

impl<W: Wire + 'static> Driver for App<W> {
    fn view<'a>(&'a self, field: &'a Field) -> View<'a> {
        View {
            title: &self.title,
            message: &self.message,
            users: &[],
            chosen: 0,
            notice: field.notice_ref(),
            body: match self.body {
                BodyKind::Field => Body::Field(field.view()),
                BodyKind::Confirm | BodyKind::Picture => Body::Confirm, // this prompt never asks for a picture
            },
            keys: &self.keys,
        }
    }

    /// Between prompts (an answered card in its grace) Escape hides the card, other keys do nothing.
    fn key(&mut self, key: &Key, _: &mut Field) -> Option<Next> {
        if self.asking().is_some() {
            return None;
        }
        if matches!(key, Key::Escape) {
            self.unmap();
            return Some(Next::Hide);
        }
        Some(Next::Stay)
    }

    fn action(&mut self, action: Action, field: &mut Field) -> Next {
        let Some(kind) = self.asking() else {
            // Nothing asked: only the compositor closing the answered card means anything.
            if action == Action::Cancel {
                self.unmap();
                return Next::Hide;
            }
            return Next::Stay;
        };
        match action {
            Action::None | Action::NextUser => Next::Stay,
            Action::Redraw => Next::Redraw,
            Action::Mismatch => {
                field.notice(Notice::Error(MISMATCH.to_owned()));
                Next::Redraw
            }
            Action::Submit => {
                let answer = if kind == Kind::Confirm { Answer::Confirmed } else { Answer::Password };
                self.answer(In::Answered(answer), Some(field.secret()));
                field.reset();
                field.clear_notice();
                if self.arm_grace() {
                    Next::Redraw
                } else {
                    self.unmap();
                    Next::Hide
                }
            }
            Action::Cancel => {
                self.answer(In::Answered(Answer::Cancelled), None);
                field.reset();
                field.clear_notice();
                self.unmap();
                Next::Hide
            }
        }
    }
}

/// Applies the effects the steps left, in order, with the whole shell at hand.
fn settle<W: Wire + 'static>(shell: &mut Shell<App<W>>) {
    while !shell.driver.effects.is_empty() {
        let effects = std::mem::take(&mut shell.driver.effects);
        for effect in effects {
            match effect {
                Effect::Show | Effect::Update => card(shell),
                Effect::Hide => {
                    shell.field.reset();
                    shell.field.clear_notice();
                    shell.driver.unmap();
                    shell.hide();
                }
                Effect::Arm(at) => arm_deadline(shell, at),
                Effect::Disarm => shell.driver.remove(Token::Deadline),
                Effect::Idle => arm_idle(shell, Instant::now() + IDLE),
                Effect::Busy => shell.driver.remove(Token::Idle),
            }
        }
    }
}

/// A prompt asks: the card shows it (or the card on screen is updated) once the turn is ours.
fn card<W: Wire + 'static>(shell: &mut Shell<App<W>>) {
    let Shell { driver, field, .. } = shell;
    if driver.asking().is_none() {
        return;
    }
    driver.remove(Token::Grace);
    driver.prepare(field);
    driver.wanted = true;
    if driver.may_show {
        if shell.shown() {
            shell.rearm();
            shell.redraw();
        } else {
            shell.show();
        }
    } else if driver.waiting.is_none() {
        ask_for_turn(shell);
    }
}

fn arm_deadline<W: Wire + 'static>(shell: &mut Shell<App<W>>, at: Instant) {
    let driver = &mut shell.driver;
    driver.remove(Token::Deadline);
    let inserted = driver.handle.as_ref().map(|h| {
        h.insert_source(Timer::from_deadline(at), |_, _, shell: &mut Shell<App<W>>| {
            shell.driver.deadline = None;
            if shell.driver.asking().is_some() {
                give_up(shell, In::TimedOut);
            }
            TimeoutAction::Drop
        })
    });
    match inserted {
        Some(Ok(token)) => driver.deadline = Some(token),
        // Without its deadline a card could wait forever: it is answered "no" and hidden at once.
        _ => {
            log("no deadline");
            give_up(shell, In::Answered(Answer::Cancelled));
        }
    }
}

/// The asked card ends without an answer (`input`: the deadline or a cancel): "no" goes to the
/// caller, the field is wiped, and the card hides and lets go of its turn.
fn give_up<W: Wire + 'static>(shell: &mut Shell<App<W>>, input: In) {
    shell.driver.answer(input, None);
    shell.field.reset();
    shell.field.clear_notice();
    shell.driver.unmap();
    shell.hide();
}

fn arm_idle<W: Wire + 'static>(shell: &mut Shell<App<W>>, at: Instant) {
    let driver = &mut shell.driver;
    driver.remove(Token::Idle);
    let inserted = driver.handle.as_ref().map(|h| {
        h.insert_source(Timer::from_deadline(at), |_, _, shell: &mut Shell<App<W>>| {
            shell.driver.idle = None;
            // A call that came with the timer is served first: it cancels the exit.
            if let Some(keyring) = shell.driver.keyring.as_mut() {
                keyring.drain(&mut shell.driver.effects);
            }
            settle(shell);
            if shell.driver.idle.is_none() && shell.driver.keyring.as_ref().is_some_and(Keyring::idle) {
                shell.exit(0);
            }
            TimeoutAction::Drop
        })
    });
    match inserted {
        Some(Ok(token)) => driver.idle = Some(token),
        _ => {
            log("no idle timer");
            shell.exit(0);
        }
    }
}

/// Asks for the card's turn; a turn that cannot be asked for does not keep the card from showing.
fn ask_for_turn<W: Wire + 'static>(shell: &mut Shell<App<W>>) {
    let Some(handle) = shell.driver.handle.clone() else { return };
    let ask = shell.driver.turn_asks;
    match runtime_from(|k| std::env::var_os(k)).map(|dir| ask_turn(&dir)) {
        Some(Ok(Ask::Now(turn))) => turn_came(shell, ask, Some(turn)),
        Some(Ok(Ask::Later(channel))) => {
            let inserted = handle.insert_source(channel, move |event, _, shell: &mut Shell<App<W>>| match event {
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

/// The turn of waiter number `ask` came (None: it could not be had, the card shows anyway). With
/// no card wanted any more, the turn goes at once.
fn turn_came<W: Wire + 'static>(shell: &mut Shell<App<W>>, ask: u64, turn: Option<Turn>) {
    let driver = &mut shell.driver;
    if driver.turn_asks != ask {
        return;
    }
    driver.turn_asks += 1;
    // The waiter has answered: its channel leaves the loop once this dispatch is over (not from
    // inside its own callback).
    if let (Some(token), Some(handle)) = (driver.waiting.take(), &driver.handle) {
        let remover = handle.clone();
        handle.insert_idle(move |_| remover.remove(token));
    }
    if !driver.wanted {
        return;
    }
    driver.turn = turn;
    driver.may_show = true;
    if !shell.shown() {
        shell.show();
    }
}

/// The program on the session bus.
pub fn run() -> i32 {
    match Bus::connect(None) {
        Ok(bus) => serve(bus, limit_of(std::env::var(LIMIT_VAR).ok().as_deref())),
        Err(ConnectError::NoBus) => {
            log("no session bus");
            1
        }
        Err(ConnectError::NameTaken) => {
            log("another prompter runs");
            1
        }
    }
}

/// Serves `bus` without a compositor until a card is asked, then with one; returns the exit code.
pub fn serve(bus: Bus, limit: Duration) -> i32 {
    let mut keyring = Keyring::new(bus, limit);
    let mut before = Before::new(Instant::now());
    let mut effects = Vec::new();
    loop {
        keyring.drain(&mut effects);
        let now = Instant::now();
        for effect in effects.drain(..) {
            before.apply(effect, now);
        }
        if before.card {
            match shell::connect(App::new(), NAMESPACE) {
                Ok((event_loop, shell)) => return with_card(event_loop, shell, keyring, before),
                // No compositor: the prompt is answered "no", as if cancelled, and the bus served on.
                Err(_) => {
                    keyring.answer(In::Answered(Answer::Cancelled), None, &mut effects);
                    before.card = false;
                    continue;
                }
            }
        }
        if !keyring.wire.connected() {
            log("bus lost");
            return 0;
        }
        let timeout = match before.idle_at {
            Some(at) if at <= now => return 0,
            Some(at) => i32::try_from((at - now).as_millis() + 1).unwrap_or(i32::MAX),
            None => -1,
        };
        let mut fd = libc::pollfd { fd: keyring.wire.fd(), events: libc::POLLIN, revents: 0 };
        // SAFETY: one valid pollfd, and the count says so.
        unsafe { libc::poll(&mut fd, 1, timeout) };
    }
}

/// The loop with the card: the bus as a source, the state kept so far as timers, the card asked.
fn with_card(event_loop: EventLoop<'static, Shell<App<Bus>>>, mut shell: Shell<App<Bus>>, keyring: Keyring<Bus>, before: Before) -> i32 {
    let handle = event_loop.handle();
    // SAFETY: the bus's fd stays open as long as the bus, which outlives this borrow.
    let source = unsafe { BorrowedFd::borrow_raw(keyring.wire.fd()) }.try_clone_to_owned();
    let Ok(source) = source else {
        log("no bus source");
        return EXIT_FAILED;
    };
    let inserted = handle.insert_source(Generic::new(source, Interest::READ, Mode::Level), |_, _, shell: &mut Shell<App<Bus>>| {
        if let Some(keyring) = shell.driver.keyring.as_mut() {
            keyring.drain(&mut shell.driver.effects);
        }
        settle(shell);
        if shell.driver.keyring.as_ref().is_some_and(|k| !k.wire.connected()) {
            log("bus lost");
            shell.exit(0);
            return Ok(PostAction::Remove);
        }
        Ok(PostAction::Continue)
    });
    if inserted.is_err() {
        log("no bus source");
        return EXIT_FAILED;
    }
    let driver = &mut shell.driver;
    driver.keyring = Some(keyring);
    driver.handle = Some(handle);
    if let Some(at) = before.idle_at {
        arm_idle(&mut shell, at);
    }
    if let Some(at) = before.deadline_at {
        shell.driver.effects.push(Effect::Arm(at));
    }
    shell.driver.effects.push(Effect::Show);
    settle(&mut shell);
    shell::run(event_loop, shell)
}

#[cfg(test)]
mod tests;
