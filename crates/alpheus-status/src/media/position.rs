//! A player's position now, computed from its last reading, and a duration as a clock.

use alpheus_sources::session::players::player::Player;
use alpheus_sources::session::players::status::Status;
use std::time::Instant;

/// Where the track is now: the last position read, plus the time since × Rate
/// while Playing, clamped to [0, length]. None when the position or the length is unknown. MPRIS
/// does not signal the position, so it is computed; see docs/decisions.md, "The media popup
/// computes the position, and reads it only while open".
pub fn position_now(p: &Player, now: Instant) -> Option<u64> {
    let (Some(sync), Some(length)) = (p.position, p.track.length_us) else { return None };
    let advanced = if p.status == Status::Playing {
        // Saturating: f64 → u64 clamps, and a NaN (never stored: `rate` refuses it) is 0.
        // `saturating_duration_since` is zero when `now` is before the sync (a clock behind it).
        (now.saturating_duration_since(sync.at).as_secs_f64() * 1e6 * p.rate) as u64
    } else {
        0
    };
    Some(sync.us.saturating_add(advanced).min(length))
}

/// "m:ss", "h:mm:ss" from one hour. Microseconds in, whole seconds shown (rounded down).
pub fn clock(us: u64) -> String {
    let s = us / 1_000_000;
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    // `{m:02}` pads to two digits.
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}
