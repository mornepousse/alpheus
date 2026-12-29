//! The six do-not-disturb choices the quick panel and the control center's Home tab offer.
//!
//! Their labels, the one a state marks, and the request each one sends.
//!
//! Never:
//! - read a clock or a file, or run anything: `dnd_request` takes the time it is given, and the
//!   caller sends the request;
//! - panic.
//!
//! See: docs/features/quick-settings.md, docs/features/control-center.md,
//! docs/decisions.md ("The do-not-disturb detail marks and opens by the current state").

use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::launcher_ipc::verbs::dnd::DndVerb;
use alpheus_common::launcher_ipc::verbs::dnd_end::DndEnd;
use alpheus_common::local_time::wall_clock::next_local;

/// One entry of the detail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DndChoice {
    Off,
    /// On for this many seconds.
    For(u32),
    /// On until `[quick] dnd_until`'s next local time.
    Until,
    Untimed,
}

/// The entries, top to bottom.
pub const CHOICES: [DndChoice; 6] =
    [DndChoice::Off, DndChoice::For(1800), DndChoice::For(3600), DndChoice::For(7200), DndChoice::Until, DndChoice::Untimed];

/// An entry's text; `until` is `[quick] dnd_until`.
pub fn label(c: DndChoice, until: (u32, u32)) -> String {
    match c {
        DndChoice::Off => "Off".into(),
        DndChoice::For(1800) => "30 minutes".into(),
        DndChoice::For(3600) => "1 hour".into(),
        DndChoice::For(7200) => "2 hours".into(),
        DndChoice::For(s) => format!("{} minutes", s / 60),
        DndChoice::Until => format!("Until {:02}:{:02}", until.0, until.1),
        DndChoice::Untimed => "Until I turn it off".into(),
    }
}

/// Where `choice` is in `CHOICES`.
fn position(choice: DndChoice) -> Option<usize> {
    CHOICES.iter().position(|c| *c == choice)
}

/// The entry carrying the ●: off marks `Off`; on and untimed (sharing included) `Until I turn it
/// off`; a timed end whose local time is `dnd_until` the `Until` one; anything else (a duration, an
/// end elsewhere) nothing; an unknown state nothing. See docs/decisions.md, "The do-not-disturb detail
/// marks and opens by the current state".
pub fn marked(on: Option<bool>, end: Option<(u8, u8)>, until: (u32, u32)) -> Option<usize> {
    // `?` after a value that is None ends the function with None: an unknown state marks nothing.
    let on = on?;
    match (on, end) {
        (false, _) => position(DndChoice::Off),
        (true, None) => position(DndChoice::Untimed),
        (true, Some((h, m))) => {
            if (u32::from(h), u32::from(m)) == until {
                position(DndChoice::Until)
            } else {
                None
            }
        }
    }
}

/// The request the CLI sends for `c` (`alpheus-launch --dnd …`, `launcher_ipc::request::Request`). None: the
/// `Until` time cannot be placed.
pub fn dnd_request(c: DndChoice, until: (u32, u32), now: i64) -> Option<Request> {
    Some(match c {
        DndChoice::Off => Request::Dnd(DndVerb::Off),
        DndChoice::For(s) => Request::DndOn(DndEnd::For(s)),
        DndChoice::Until => {
            let at = next_local(until.0, until.1, now)?;
            Request::DndOn(DndEnd::Until(u64::try_from(at).ok()?))
        }
        DndChoice::Untimed => Request::Dnd(DndVerb::On),
    })
}
