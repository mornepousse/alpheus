//! `Hold`, the lock bookkeeping of a shutdown step after a clock check.

use std::time::Instant;

/// The lock bookkeeping after a clock check: whether a step is held, when the session was last
/// really looked at, and the log line the change calls for.
#[derive(Debug, PartialEq, Eq)]
pub struct Hold {
    pub held: bool,
    pub seen: Option<Instant>,
    pub line: Option<&'static str>,
}

/// What the check's lookup (`looked`: None when none was made, Some(locked) otherwise; `memo` says
/// a locked answer came from the memo) does to the bookkeeping (`held`, `seen`) at `now`. A check
/// that made no look has nothing due and nothing held (a wall clock stepped back before the
/// warning): whatever was held is let go, silently.
pub fn hold_after(looked: Option<bool>, memo: bool, held: bool, seen: Option<Instant>, now: Instant) -> Hold {
    match looked {
        Some(true) => {
            Hold { held: true, seen: if memo { seen } else { Some(now) }, line: (!held).then_some("timer: shutdown waits for the unlock") }
        }
        Some(false) if held => Hold { held: false, seen: None, line: Some("timer: shutdown goes on after the unlock") },
        Some(false) => Hold { held, seen, line: None },
        None => Hold { held: false, seen: None, line: None },
    }
}
