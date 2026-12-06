//! Do-not-disturb as a model: on or off, with an end when timed, and a flag saying a screen capture
//! turned it on.
//!
//! This is the pure half of do-not-disturb. `Dnd` is the state and the changes made to it (a verb,
//! a capture starting or ending, the end being reached), `Saved` (in `alpheus_common::dnd_file`, which the control
//! center reads too) is the state file's text. The other half, `app.rs`, applies a state: it writes the file, tells the server and
//! the bell, and arms the timer of the end. Times here are Unix seconds (counted from 1 January
//! 1970) handed in by the caller.
//!
//! Never:
//! - read the clock, a file or a setting: the caller passes `now` and the file's text;
//! - start anything (a thread, a process, a timer);
//! - panic (a guardrail, `the_notification_server_has_no_panicking_path`, covers this file).
//!
//! See: docs/features/notifications.md, and
//! docs/decisions.md ("The do-not-disturb file holds one of three forms", "The user's choice wins
//! over a capture", "A timed do-not-disturb ends on the wall clock").

use alpheus_common::dnd_file::Saved;
use alpheus_common::launcher_ipc::DndVerb;

/// The do-not-disturb state: on or off, its end (Unix seconds) when it is timed, and whether a
/// screen capture is what turned it on (so that the capture's end turns it off).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Dnd {
    pub on: bool,
    pub until: Option<u64>,
    pub by_sharing: bool,
}

impl Dnd {
    /// The state read at startup: an end already passed and a sharing state read as off (the
    /// capture is evaluated again), a file with no end as untimed.
    pub fn loaded(saved: Option<Saved>, now: u64) -> Dnd {
        match saved {
            Some(Saved::On) => Dnd::user(true),
            Some(Saved::Until(t)) if t > now => Dnd { on: true, until: Some(t), by_sharing: false },
            Some(Saved::Until(_) | Saved::Sharing) | None => Dnd::default(),
        }
    }

    /// What the file holds for this state (None: no file).
    pub fn saved(&self) -> Option<Saved> {
        match (self.on, self.by_sharing, self.until) {
            (false, ..) => None,
            (true, true, _) => Some(Saved::Sharing),
            (true, false, Some(t)) => Some(Saved::Until(t)),
            (true, false, None) => Some(Saved::On),
        }
    }

    /// Every user path: untimed, never by sharing, so the user's choice wins.
    pub fn user(on: bool) -> Dnd {
        Dnd { on, until: None, by_sharing: false }
    }

    /// `alpheus-launch --dnd`: `on` takes the end given (None: untimed), `toggle` flips and is never timed.
    pub fn after_verb(self, verb: DndVerb, until: Option<u64>) -> Dnd {
        match verb {
            DndVerb::On => Dnd { on: true, until, by_sharing: false },
            DndVerb::Off => Dnd::user(false),
            DndVerb::Toggle => Dnd::user(!self.on),
        }
    }

    /// A capture started (true) or ended (false): on only from off, off only for its own turning on.
    pub fn after_sharing(self, sharing: bool) -> Dnd {
        match (sharing, self.on, self.by_sharing) {
            (true, false, _) => Dnd { on: true, until: None, by_sharing: true },
            (false, true, true) => Dnd::default(),
            _ => self,
        }
    }

    /// Off once `now` reaches the end (the wall clock: the monotonic timer drifts across a suspend);
    /// with a screen shared and `dnd_while_sharing` on (`sharing`), it hands over to sharing instead,
    /// so the capture's end turns it off as usual.
    pub fn expired(self, now: u64, sharing: bool) -> Dnd {
        match self.until {
            Some(t) if self.on && now >= t => {
                if sharing {
                    Dnd { on: true, until: None, by_sharing: true }
                } else {
                    Dnd::default()
                }
            }
            _ => self,
        }
    }
}

#[cfg(test)]
mod tests {
    //! Tests of the do-not-disturb model: the state file's text, what a start-up makes of it, and
    //! each change of state. No clock and no file: each test passes the time it wants.
    use super::*;

    const OFF: Dnd = Dnd { on: false, until: None, by_sharing: false };
    const UNTIMED: Dnd = Dnd { on: true, until: None, by_sharing: false };
    const SHARING: Dnd = Dnd { on: true, until: None, by_sharing: true };
    fn timed(t: u64) -> Dnd {
        Dnd { on: true, until: Some(t), by_sharing: false }
    }

    #[test]
    fn loaded_drops_a_past_end_and_a_sharing_state() {
        assert_eq!(Dnd::loaded(Some(Saved::Until(100)), 100), OFF);
        assert_eq!(Dnd::loaded(Some(Saved::Until(101)), 100), timed(101));
        assert_eq!(Dnd::loaded(Some(Saved::Sharing), 100), OFF);
        assert_eq!(Dnd::loaded(None, 100), OFF);
        assert_eq!(Dnd::loaded(Some(Saved::On), 100), UNTIMED);
    }

    #[test]
    fn each_launch_verb_sets_the_end_or_clears_it() {
        assert_eq!(OFF.after_verb(DndVerb::On, Some(5)), timed(5));
        assert_eq!(OFF.after_verb(DndVerb::On, None), UNTIMED);
        assert_eq!(timed(5).after_verb(DndVerb::On, None), UNTIMED);
        assert_eq!(UNTIMED.after_verb(DndVerb::On, Some(9)), timed(9));
        assert_eq!(timed(5).after_verb(DndVerb::Off, None), OFF);
        assert_eq!(timed(5).after_verb(DndVerb::Toggle, None), OFF);
        assert_eq!(OFF.after_verb(DndVerb::Toggle, None), UNTIMED);
        assert_eq!(SHARING.after_verb(DndVerb::On, None), UNTIMED, "the user's word clears by-sharing");
    }

    #[test]
    fn the_user_clears_the_end_and_sharing() {
        assert_eq!(Dnd::user(true), Dnd { on: true, until: None, by_sharing: false });
        assert_eq!(Dnd::user(false), OFF);
    }

    #[test]
    fn sharing_turns_on_only_from_off_and_turns_off_only_its_own() {
        assert_eq!(OFF.after_sharing(true), SHARING);
        assert_eq!(SHARING.after_sharing(false), OFF);
        assert_eq!(UNTIMED.after_sharing(true).after_sharing(false), UNTIMED);
        assert_eq!(SHARING.after_sharing(true), SHARING, "twice is once");
        assert_eq!(OFF.after_sharing(false), OFF);
        assert_eq!(SHARING.after_verb(DndVerb::Off, None).after_sharing(false), OFF);
        assert_eq!(Dnd::user(false).after_sharing(false), OFF);
        assert_eq!(Dnd::user(true).after_sharing(false), UNTIMED, "the user's on survives the capture's end");
        assert_eq!(timed(7).after_sharing(true).after_sharing(false), timed(7));
    }

    #[test]
    fn a_timed_state_goes_off_once_its_end_is_reached() {
        assert_eq!(timed(100).expired(99, false), timed(100));
        assert_eq!(timed(100).expired(100, false), OFF);
        assert_eq!(timed(100).expired(u64::MAX, false), OFF);
        assert_eq!(UNTIMED.expired(u64::MAX, false), UNTIMED, "no end, no expiry");
        assert_eq!(SHARING.expired(u64::MAX, false), SHARING);
        assert_eq!(OFF.expired(5, false), OFF);
    }

    #[test]
    fn an_end_during_a_share_hands_over_to_sharing() {
        assert_eq!(timed(100).expired(100, true), SHARING);
        assert_eq!(timed(100).expired(99, true), timed(100), "not yet: unchanged");
        assert_eq!(UNTIMED.expired(u64::MAX, true), UNTIMED);
        assert_eq!(OFF.expired(5, true), OFF);
        assert_eq!(timed(100).expired(100, true).after_sharing(false), OFF, "the cast's end turns it off");
    }

    #[test]
    fn saved_of_each_state() {
        assert_eq!(OFF.saved(), None);
        assert_eq!(UNTIMED.saved(), Some(Saved::On));
        assert_eq!(timed(9).saved(), Some(Saved::Until(9)));
        assert_eq!(SHARING.saved(), Some(Saved::Sharing));
    }
}
