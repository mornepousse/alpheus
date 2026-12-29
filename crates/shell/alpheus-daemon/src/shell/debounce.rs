//! How long after an overlay opens a second press of its key is the same press again, not a close.
//!
//! See: docs/decisions.md ("The verb opens the popup under the chip").

use std::time::{Duration, Instant};

/// How long after the launcher opens a Toggle is still ignored
/// (pinned by `a_toggle_within_the_debounce_window_is_ignored_but_still_acked`, the launcher's): with a press bind, Hyprland fires the bind a second time on
/// release once the launcher has grabbed the keyboard, so a second Toggle
/// lands here a few ms to ~200 ms after the open and would otherwise close
/// the box right back. Ignoring it is what keeps the press bind usable — a
/// release bind misses whenever the user lets go of Super before Space.
pub(crate) const TOGGLE_DEBOUNCE: Duration = Duration::from_millis(250);

/// Whether a Toggle arriving `since_open` after the launcher opened must be
/// ignored rather than close it (see `TOGGLE_DEBOUNCE`). A real double click
/// on the bar button within the window is treated the same way — ignored,
/// not a bug.
pub(crate) fn toggle_is_debounced(since_open: Duration) -> bool {
    since_open < TOGGLE_DEBOUNCE
}

/// Whether a verb arriving at `now` is the key press that opened the panel again (Hyprland
/// re-fires a press bind; `shell::debounce::TOGGLE_DEBOUNCE`, as Mod+Space): ignored rather than
/// closing it. Only a verb-opened panel (`opened`) is guarded.
pub(crate) fn verb_debounced(opened: Option<Instant>, now: Instant) -> bool {
    match opened {
        Some(at) => toggle_is_debounced(now.saturating_duration_since(at)),
        None => false,
    }
}
