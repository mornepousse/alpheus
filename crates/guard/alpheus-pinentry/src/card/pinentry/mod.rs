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
use std::io::Write;
use std::time::Duration;

use alpheus_card::card::body::Body;
use alpheus_card::card::view::View;
use alpheus_card::input::action::Action;
use alpheus_card::input::field::Field;
use alpheus_card::input::field::echo::Echo;
use alpheus_card::input::field::notice::Notice;
use alpheus_card::input::field::stage::Stage;
use alpheus_card::input::key::Key;
use alpheus_card::screen::driver::Driver;
use alpheus_card::screen::next::Next;
use alpheus_card::screen::shell::Shell;
use alpheus_card::screen::turn::Turn;
use alpheus_card::secret::Secret;
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{LoopHandle, RegistrationToken};

use self::app::{on_grace, pump};
use crate::card::labels::{keys, prompt_of, title_of};
use crate::protocol::assuan::escape_into;
use crate::protocol::card_ask::CardAsk;
use crate::protocol::lines::Lines;
use crate::protocol::session::Session;

/// pinentry's cancel (`GPG_ERR_CANCELED` from the pinentry source).
pub const ERR_CANCELLED: &str = "ERR 83886179 Operation cancelled";
/// An answer too long for its escaped `D` line (`GPG_ERR_TOO_LARGE`).
pub const ERR_TOO_LARGE: &str = "ERR 83886147 Too large";
const DEFAULT_REPEAT: &str = "Repeat:";
const DEFAULT_MISMATCH: &str = "The two entries differ";
/// How long an answered card stays up for a retry (`SETERROR` then `GETPIN` updates it in place).
/// The card holds the keyboard: a gpg-agent that stalls after the answer (a hung card reader) must
/// not keep it, so the card hides after this, or at once on Escape (ruling R7).
pub const GRACE: Duration = Duration::from_secs(3);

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
        let inserted = handle.insert_source(Timer::from_duration(GRACE), |_, (), shell: &mut Shell<Pinentry>| {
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

/// `D <escaped answer>\n`, built in a locked buffer; None when it does not fit.
pub fn data_line(answer: &[u8]) -> Option<Secret> {
    let mut line = Secret::new();
    let built = line.push('D') && line.push(' ') && escape_into(answer, &mut line) && line.push('\n');
    built.then_some(line)
}

/// Writes `line` and its end; false when gpg-agent has gone.
fn send(out: &mut File, line: &str) -> bool {
    writeln!(out, "{line}").is_ok()
}

pub mod app;

#[cfg(test)]
mod tests;
