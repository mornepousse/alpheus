//! The end of a timed do-not-disturb: the Unix time a requested end falls at, and how long to wait for it.

use alpheus_common::launcher_ipc::verbs::dnd_end::{DND_MAX_SECS, DND_MIN_SECS, DndEnd};
use std::time::Duration;

/// The slack past the longest `--for` that an `--until` may reach: a local `HH:MM` tomorrow is at
/// most 24 h away, and a clock change an hour either way.
const DND_UNTIL_SLACK_SECS: u64 = 3_600;

/// The Unix time a requested end falls at, `now` being the Unix time. The wire is not trusted:
/// a `For` outside 1 minute to 24 hours and an `Until` that is past, or more than 25 hours ahead,
/// are refused (an `Until` in the past turns nothing on). `saturating_add` stops at the largest
/// number instead of wrapping round, so no overflow.
pub(crate) fn dnd_end_unix(end: DndEnd, now: u64) -> Result<u64, String> {
    match end {
        DndEnd::For(s) if (DND_MIN_SECS..=DND_MAX_SECS).contains(&s) => Ok(now.saturating_add(u64::from(s))),
        DndEnd::For(_) => Err("do-not-disturb lasts 1 minute to 24 hours".into()),
        DndEnd::Until(t) if t > now && t - now <= u64::from(DND_MAX_SECS) + DND_UNTIL_SLACK_SECS => Ok(t),
        DndEnd::Until(_) => Err("the end must be within the next 24 hours".into()),
    }
}

/// How long to wait for an end at Unix time `until`: never more than the longest legal end (a file
/// holding a far one is re-checked then, `dnd_tick`), so `Instant + wait` cannot overflow.
pub(super) fn dnd_wait(until: u64, now: u64) -> Duration {
    Duration::from_secs(until.saturating_sub(now).min(u64::from(DND_MAX_SECS) + DND_UNTIL_SLACK_SECS))
}
