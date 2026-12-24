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
use alpheus_card::card::view::View;
use alpheus_card::input::action::Action;
use alpheus_card::input::field::Field;
use alpheus_card::input::field::echo::Echo;
use alpheus_card::input::field::notice::Notice;
use alpheus_card::input::key::Key;
use alpheus_card::screen::body_kind::BodyKind;
use alpheus_card::screen::driver::Driver;
use alpheus_card::screen::next::Next;
use alpheus_card::screen::shell::{self, EXIT_FAILED, Shell};
use alpheus_card::screen::turn::Turn;
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{EventLoop, Interest, LoopHandle, Mode, PostAction, RegistrationToken};

use self::settle::{arm_idle, settle};
use crate::card::before::Before;
use crate::card::effect::Effect;
use crate::card::keyring::Keyring;
use crate::card::labels::{keys_of, title_of};
use crate::card::wire::Wire;
use crate::log::log;
use crate::prompt::answer::Answer;
use crate::prompt::input::In;
use crate::prompt::kind::Kind;
use crate::wire::bus::Bus;
use crate::wire::bus::connect_error::ConnectError;

/// The layer namespace of the card and its scrims.
pub const NAMESPACE: &str = "alpheus-keyring-prompt";
/// The field's prompts: gcr's dialog words.
pub const PASSWORD_PROMPT: &str = "Password: ";
pub const CONFIRM_PROMPT: &str = "Confirm: ";
pub const MISMATCH: &str = "Passwords do not match";
/// A prompt not answered this long after its `PerformPrompt` is answered "no", screen locked or not.
pub const LIMIT: Duration = Duration::from_secs(5 * 60);
/// How long an answered card stays up for a retry (ruling R7, as the pinentry).
pub const GRACE: Duration = Duration::from_secs(3);
/// The limit in milliseconds, for the headless tests; read by debug builds only (ruling R2).
const LIMIT_VAR: &str = "ALPHEUS_TEST_KEYRING_LIMIT_MS";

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

#[derive(Clone, Copy)]
enum Token {
    Deadline,
    Grace,
    Idle,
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

mod settle;

#[cfg(test)]
mod tests;
