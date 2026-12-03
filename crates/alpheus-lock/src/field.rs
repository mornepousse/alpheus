//! The password field (spec § 2), with no Wayland: what a key does, what the field shows, when its
//! message goes. The session feeds it keys (`keys::Key`, already layout-resolved by xkbcommon) and
//! the authentication child's answers, and paints what `show` says. It shows dots, never text.

use crate::secret::Secret;
use alpheus_daemon::keys::Key;
use std::time::{Duration, Instant};

/// Cells of the field's content: the dots stop growing there (spec § 2).
pub const FIELD_CELLS: u16 = 30;
/// How long "Wrong password" stays (spec § 2).
pub const WRONG_FOR: Duration = Duration::from_secs(2);
pub const CHECKING: &str = "checking…";
pub const WRONG: &str = "Wrong password";
pub const UNAVAILABLE: &str = "Authentication unavailable";
/// The password was right, the account is refused (Mae, 2026-10-09); shown like WRONG, with the
/// system's message on a second line (`detail`) when PAM sent one.
pub const ACCOUNT_REFUSED: &str = "Account refused by the system";
/// An attempt longer than the buffer (`secret::CAPACITY`), refused before PAM; shown like WRONG.
pub const TOO_LONG: &str = "Password too long";

/// What the field shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Show {
    /// One dot per character typed, at most FIELD_CELLS.
    Dots(u16),
    Message(&'static str, Tone),
    Empty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// `fg_dim`: checking.
    Dim,
    /// `error`: wrong password, authentication unavailable.
    Error,
}

/// What a key asks of the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Nothing,
    Redraw,
    Submit,
    /// Enter on an attempt longer than the buffer: nothing is sent, the field is cleared; the
    /// session calls `too_long(now)` and arms the message timer, as for a wrong password.
    TooLong,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Status {
    Idle,
    Checking,
    Wrong(Instant),
    TooLong(Instant),
    /// Until the next key press: no deadline.
    Refused,
    /// The attempt could not even be sent (nothing written): says UNAVAILABLE for WRONG_FOR.
    Unsent(Instant),
    Unavailable,
}

pub struct Field {
    secret: Secret,
    status: Status,
    /// A key was refused for lack of room: the buffer no longer holds what was typed, so this
    /// attempt is never sent (Enter says TooLong instead). Cleared with the text, or once
    /// Backspace has emptied the field.
    overflowed: bool,
    /// The system's message under ACCOUNT_REFUSED (never typed text); empty otherwise.
    detail: String,
}

impl Field {
    pub fn new() -> Field {
        Field { secret: Secret::new(), status: Status::Idle, overflowed: false, detail: String::new() }
    }

    pub fn is_locked(&self) -> bool {
        self.secret.is_locked()
    }

    /// `key`; `can_submit`: the session is locked and an authentication child is there (plan
    /// Decision 4).
    pub fn key(&mut self, key: Key, can_submit: bool) -> Action {
        // Any key press ends the refusal; a character is then typed as usual.
        let refused = self.status == Status::Refused;
        if refused {
            self.status = Status::Idle;
            self.detail.clear();
        }
        match (self.key_pressed(key, can_submit), refused) {
            (Action::Nothing, true) => Action::Redraw,
            (action, _) => action,
        }
    }

    fn key_pressed(&mut self, key: Key, can_submit: bool) -> Action {
        match key {
            Key::Char(c) => {
                if !self.secret.push(c) {
                    self.overflowed = true;
                    return Action::Nothing;
                }
                self.calm();
                Action::Redraw
            }
            Key::Backspace => {
                if self.secret.pop() {
                    if self.secret.is_empty() {
                        self.overflowed = false;
                    }
                    Action::Redraw
                } else {
                    Action::Nothing
                }
            }
            Key::Escape | Key::CtrlU => {
                let had = !self.secret.is_empty() || self.timed();
                self.clear();
                self.calm();
                if had { Action::Redraw } else { Action::Nothing }
            }
            Key::Enter if self.overflowed => {
                self.clear();
                Action::TooLong
            }
            Key::Enter => {
                if can_submit && self.status != Status::Checking && !self.secret.is_empty() {
                    Action::Submit
                } else {
                    Action::Nothing
                }
            }
            _ => Action::Nothing,
        }
    }

    /// The text goes, and an overflowed attempt with it.
    fn clear(&mut self) {
        self.secret.wipe();
        self.overflowed = false;
    }

    /// A timed message shows ("Wrong password" or "Password too long").
    fn timed(&self) -> bool {
        matches!(self.status, Status::Wrong(_) | Status::TooLong(_) | Status::Unsent(_))
    }

    /// The failure message goes once the person acts; "unavailable" stays until the next attempt.
    fn calm(&mut self) {
        if self.timed() {
            self.status = Status::Idle;
            self.detail.clear();
        }
    }

    pub fn secret(&self) -> &[u8] {
        self.secret.bytes()
    }

    /// The attempt went to the child: its text is wiped, the field says "checking…".
    pub fn submitted(&mut self) {
        self.clear();
        self.status = Status::Checking;
    }

    pub fn failed(&mut self, now: Instant) {
        self.status = Status::Wrong(now + WRONG_FOR);
    }

    /// After `Action::TooLong`: "Password too long" for WRONG_FOR. Never over an attempt in
    /// flight: `Checking` is the one-at-a-time guard, and only the child's answer ends it.
    pub fn too_long(&mut self, now: Instant) {
        if self.status != Status::Checking {
            self.status = Status::TooLong(now + WRONG_FOR);
        }
    }

    /// After `Verdict::AccountRefused`: ACCOUNT_REFUSED until the next key press (Mae,
    /// 2026-10-10), `message` (already cleaned and capped by the wire) as its second line when
    /// not empty.
    pub fn refused(&mut self, message: String) {
        self.status = Status::Refused;
        self.detail = message;
    }

    /// The second line under the message, while ACCOUNT_REFUSED shows (Task 5 draws it).
    pub fn detail(&self) -> Option<&str> {
        (matches!(self.status, Status::Refused) && self.secret.is_empty() && !self.detail.is_empty()).then_some(self.detail.as_str())
    }

    /// The check in flight was abandoned (its child hung past the deadline and was killed; the
    /// spare took over): back to idle, the person types again.
    pub fn abandoned(&mut self) {
        if self.status == Status::Checking {
            self.status = Status::Idle;
        }
    }

    /// The attempt was never sent (refused before the wire): "Authentication unavailable" for
    /// WRONG_FOR; it was never checked, so it is not a wrong password. Its text is wiped.
    pub fn unsent(&mut self, now: Instant) {
        self.clear();
        self.status = Status::Unsent(now + WRONG_FOR);
    }

    pub fn unavailable(&mut self) {
        self.status = Status::Unavailable;
    }

    pub fn checking(&self) -> bool {
        self.status == Status::Checking
    }

    /// When the timed message goes, if one shows.
    pub fn deadline(&self) -> Option<Instant> {
        match self.status {
            Status::Wrong(at) | Status::TooLong(at) | Status::Unsent(at) => Some(at),
            _ => None,
        }
    }

    /// At or past the deadline, the message goes; true if the field changed.
    pub fn expire(&mut self, now: Instant) -> bool {
        match self.status {
            Status::Wrong(at) | Status::TooLong(at) | Status::Unsent(at) if at <= now => {
                self.status = Status::Idle;
                self.detail.clear();
                true
            }
            _ => false,
        }
    }

    pub fn show(&self) -> Show {
        let n = self.secret.chars();
        if n > 0 {
            return Show::Dots(n.min(usize::from(FIELD_CELLS)) as u16);
        }
        match self.status {
            Status::Idle => Show::Empty,
            Status::Checking => Show::Message(CHECKING, Tone::Dim),
            Status::Wrong(_) => Show::Message(WRONG, Tone::Error),
            Status::TooLong(_) => Show::Message(TOO_LONG, Tone::Error),
            Status::Refused => Show::Message(ACCOUNT_REFUSED, Tone::Error),
            Status::Unavailable | Status::Unsent(_) => Show::Message(UNAVAILABLE, Tone::Error),
        }
    }

    /// Wipes the text (on exit, or anywhere the session drops the attempt).
    pub fn wipe(&mut self) {
        self.clear();
    }
}

impl Default for Field {
    fn default() -> Self {
        Field::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secret::CAPACITY;
    use std::time::Duration;

    fn typed(s: &str) -> Field {
        let mut f = Field::new();
        for c in s.chars() {
            assert_eq!(f.key(Key::Char(c), true), Action::Redraw);
        }
        f
    }

    #[test]
    fn the_field_shows_dots_never_characters_and_stops_growing() {
        assert_eq!(Field::new().show(), Show::Empty);
        assert_eq!(typed("abc").show(), Show::Dots(3));
        assert_eq!(typed("é€").show(), Show::Dots(2), "characters, not bytes");
        assert_eq!(typed(&"x".repeat(40)).show(), Show::Dots(FIELD_CELLS), "the dots stop at the field's width");
        assert_eq!(typed(&"x".repeat(40)).secret().len(), 40, "while the password keeps every character");
    }

    #[test]
    fn backspace_escape_and_ctrl_u() {
        let mut f = typed("abc");
        assert_eq!(f.key(Key::Backspace, true), Action::Redraw);
        assert_eq!(f.secret(), b"ab");
        assert_eq!(f.key(Key::Escape, true), Action::Redraw);
        assert!(f.secret().is_empty());
        assert_eq!(f.key(Key::Escape, true), Action::Nothing, "nothing left to clear");
        assert_eq!(f.key(Key::Backspace, true), Action::Nothing);
        let mut g = typed("abc");
        assert_eq!(g.key(Key::CtrlU, true), Action::Redraw);
        assert!(g.secret().is_empty());
    }

    #[test]
    fn enter_submits_only_a_typed_password_when_it_can() {
        assert_eq!(Field::new().key(Key::Enter, true), Action::Nothing, "an empty field submits nothing");
        assert_eq!(typed("abc").key(Key::Enter, false), Action::Nothing, "not locked yet, or no child");
        assert_eq!(typed("abc").key(Key::Enter, true), Action::Submit);
    }

    #[test]
    fn one_attempt_at_a_time() {
        let mut f = typed("abc");
        f.submitted();
        assert!(f.checking());
        assert!(f.secret().is_empty(), "the attempt's text is wiped once sent");
        assert_eq!(f.show(), Show::Message(CHECKING, Tone::Dim));
        assert_eq!(f.key(Key::Char('d'), true), Action::Redraw, "typing goes on during the check");
        assert_eq!(f.key(Key::Enter, true), Action::Nothing, "but nothing is submitted while one is in flight");
        assert_eq!(f.show(), Show::Dots(1));
    }

    #[test]
    fn a_failure_says_so_for_two_seconds() {
        let mut f = typed("abc");
        f.submitted();
        let now = Instant::now();
        f.failed(now);
        assert!(!f.checking());
        assert_eq!(f.show(), Show::Message(WRONG, Tone::Error));
        assert_eq!(f.deadline(), Some(now + WRONG_FOR));
        assert!(!f.expire(now + WRONG_FOR - Duration::from_millis(1)));
        assert!(f.expire(now + WRONG_FOR));
        assert_eq!((f.show(), f.deadline()), (Show::Empty, None));
    }

    #[test]
    fn typing_or_escape_ends_the_failure_message() {
        let mut f = typed("abc");
        f.submitted();
        f.failed(Instant::now());
        assert_eq!(f.key(Key::Char('x'), true), Action::Redraw);
        assert_eq!((f.show(), f.deadline()), (Show::Dots(1), None));
        let mut g = typed("abc");
        g.submitted();
        g.failed(Instant::now());
        assert_eq!(g.key(Key::Escape, true), Action::Redraw, "the message alone is something to clear");
        assert_eq!(g.show(), Show::Empty);
    }

    #[test]
    fn unavailable_stays_until_the_next_attempt() {
        let mut f = typed("abc");
        f.unavailable();
        assert_eq!(f.show(), Show::Dots(3), "dots first");
        f.key(Key::Escape, true);
        assert_eq!(f.show(), Show::Message(UNAVAILABLE, Tone::Error), "a lost child is not a typing matter");
        f.key(Key::Char('a'), true);
        f.submitted();
        assert_eq!(f.show(), Show::Message(CHECKING, Tone::Dim));
    }

    #[test]
    fn other_keys_do_nothing() {
        let mut f = typed("abc");
        for k in [Key::Tab, Key::Up, Key::Left, Key::Delete, Key::CtrlW, Key::CtrlEnter] {
            assert_eq!(f.key(k, true), Action::Nothing);
        }
        assert_eq!(f.secret(), b"abc");
    }

    #[test]
    fn wipe_empties_everything() {
        let mut f = typed("abc");
        f.wipe();
        assert!(f.secret().is_empty());
    }

    /// Past the buffer's capacity a key is refused, and the attempt with it: what was typed is no
    /// longer what the buffer holds, so Enter never sends that cut-short prefix (a password plus
    /// stray keys must not pass as the password). Enter clears it and says why.
    #[test]
    fn an_attempt_longer_than_the_buffer_is_never_sent() {
        let mut f = typed(&"x".repeat(CAPACITY));
        assert_eq!(f.key(Key::Char('y'), true), Action::Nothing, "refused, not written");
        assert_eq!(f.secret().len(), CAPACITY);
        assert_eq!(f.key(Key::Backspace, true), Action::Redraw);
        assert_eq!(f.key(Key::Enter, true), Action::TooLong, "not submitted: the field clears and says why");
        assert!(f.secret().is_empty());
        let now = Instant::now();
        f.too_long(now);
        assert_eq!(f.show(), Show::Message(TOO_LONG, Tone::Error));
        assert_eq!(f.deadline(), Some(now + WRONG_FOR));
        assert!(f.expire(now + WRONG_FOR));
        assert_eq!(f.show(), Show::Empty);
        assert_eq!(f.key(Key::Char('a'), true), Action::Redraw);
        assert_eq!(f.key(Key::Enter, true), Action::Submit, "a fresh attempt goes through");
    }

    /// A multi-byte character that does not fit whole is refused the same way, never split.
    #[test]
    fn a_character_that_does_not_fit_whole_refuses_the_attempt() {
        let mut f = typed(&"x".repeat(CAPACITY - 1));
        assert_eq!(f.key(Key::Char('é'), true), Action::Nothing);
        assert_eq!(f.secret().len(), CAPACITY - 1, "no half character");
        assert_eq!(f.key(Key::Enter, true), Action::TooLong);
        assert!(f.secret().is_empty());
        let mut g = typed(&"x".repeat(CAPACITY - 1));
        assert_eq!(g.key(Key::Char('é'), true), Action::Nothing);
        assert_eq!(g.key(Key::CtrlU, true), Action::Redraw);
        assert_eq!(g.key(Key::Char('a'), true), Action::Redraw);
        assert_eq!(g.key(Key::Enter, true), Action::Submit, "Ctrl+U starts a clean attempt");
    }

    /// Backspace down to an empty field after an overflow: what remains (nothing) is what was
    /// typed, so the next attempt is clean.
    #[test]
    fn backspacing_to_empty_after_an_overflow_starts_a_clean_attempt() {
        let mut f = typed(&"x".repeat(CAPACITY));
        assert_eq!(f.key(Key::Char('y'), true), Action::Nothing);
        for _ in 0..CAPACITY {
            assert_eq!(f.key(Key::Backspace, true), Action::Redraw);
        }
        for c in "plover-Xyzzy-42".chars() {
            assert_eq!(f.key(Key::Char(c), true), Action::Redraw);
        }
        assert_eq!(f.key(Key::Enter, true), Action::Submit);
        assert_eq!(f.secret(), b"plover-Xyzzy-42");
    }

    /// An overflowed Enter while an attempt is in flight never ends the check: the one-at-a-time
    /// guard holds, and the session's `too_long` call shows nothing over "checking…".
    #[test]
    fn too_long_during_a_check_keeps_the_check() {
        let mut f = typed("abc");
        f.submitted();
        for _ in 0..=CAPACITY {
            f.key(Key::Char('x'), true);
        }
        assert_eq!(f.key(Key::Enter, true), Action::TooLong);
        f.too_long(Instant::now());
        assert!(f.checking(), "still in flight");
        assert_eq!((f.show(), f.deadline()), (Show::Message(CHECKING, Tone::Dim), None));
        assert_eq!(f.key(Key::Char('a'), true), Action::Redraw);
        assert_eq!(f.key(Key::Enter, true), Action::Nothing, "no second attempt while one is in flight");
    }

    /// Typing or Escape ends "Password too long" like "Wrong password".
    #[test]
    fn typing_or_escape_ends_the_too_long_message() {
        let mut f = Field::new();
        f.too_long(Instant::now());
        assert_eq!(f.key(Key::Char('a'), true), Action::Redraw);
        assert_eq!((f.show(), f.deadline()), (Show::Dots(1), None));
        let mut g = Field::new();
        g.too_long(Instant::now());
        assert_eq!(g.key(Key::Escape, true), Action::Redraw);
        assert_eq!(g.show(), Show::Empty);
    }

    /// Mae, 2026-10-10: the right password on a refused account says so, with the system's words
    /// under it, until the next key press (no timer); "Wrong password" keeps its 2 s.
    #[test]
    fn an_account_refusal_stays_until_a_key() {
        let mut f = typed("abc");
        f.submitted();
        let now = Instant::now();
        f.refused("Your account has expired".into());
        assert!(!f.checking());
        assert_eq!(f.show(), Show::Message(ACCOUNT_REFUSED, Tone::Error));
        assert_eq!(f.detail(), Some("Your account has expired"));
        assert_eq!(f.deadline(), None, "no timer");
        assert!(!f.expire(now + WRONG_FOR * 100), "time never clears it");
        assert_eq!(f.show(), Show::Message(ACCOUNT_REFUSED, Tone::Error));
        let mut g = typed("abc");
        g.submitted();
        g.refused(String::new());
        assert_eq!((g.show(), g.detail()), (Show::Message(ACCOUNT_REFUSED, Tone::Error), None), "no message: one line");
        // A character is typed as usual; any other key just clears it.
        for (key, shows) in [
            (Key::Char('x'), Show::Dots(1)),
            (Key::Escape, Show::Empty),
            (Key::CtrlU, Show::Empty),
            (Key::Backspace, Show::Empty),
            (Key::Enter, Show::Empty),
        ] {
            let mut h = typed("abc");
            h.submitted();
            h.refused("expired".into());
            assert_eq!(h.key(key, true), Action::Redraw, "{key:?} redraws");
            assert_eq!((h.show(), h.detail(), h.deadline()), (shows, None, None), "{key:?}");
        }
        let mut w = Field::new();
        w.failed(now);
        assert_eq!(w.deadline(), Some(now + WRONG_FOR), "Wrong password keeps its 2 s");
    }

    #[test]
    fn an_attempt_never_sent_says_unavailable_for_two_seconds() {
        let now = Instant::now();
        let mut f = typed("abc");
        f.unsent(now);
        assert_eq!(f.show(), Show::Message(UNAVAILABLE, Tone::Error), "dots wiped, not a wrong password");
        assert_eq!(f.deadline(), Some(now + WRONG_FOR));
        assert!(!f.checking());
        assert!(f.expire(now + WRONG_FOR));
        assert_eq!((f.show(), f.deadline()), (Show::Empty, None));
        let mut g = Field::new();
        g.unsent(now);
        assert_eq!(g.key(Key::Char('x'), true), Action::Redraw);
        assert_eq!(g.show(), Show::Dots(1), "typing ends it");
    }

    /// Mae, 2026-10-09: a check abandoned at its deadline leaves the field idle, ready for the
    /// next attempt; nothing else changes.
    #[test]
    fn an_abandoned_check_returns_to_idle() {
        let mut f = typed("abc");
        f.submitted();
        f.key(Key::Char('d'), true);
        f.abandoned();
        assert!(!f.checking());
        assert_eq!((f.show(), f.deadline()), (Show::Dots(1), None), "what was typed since stays");
        assert_eq!(f.key(Key::Enter, true), Action::Submit);
        let mut g = Field::new();
        g.failed(Instant::now());
        g.abandoned();
        assert_eq!(g.show(), Show::Message(WRONG, Tone::Error), "only a check is abandoned");
    }
}
