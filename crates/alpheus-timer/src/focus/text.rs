//! The timer's figures as text: a clock for the popup, a length for a notification.

use crate::focus::timer::SECOND_MS;

/// Seconds as a clock: `24:13`, `0:05`, `1:02:03`.
pub fn clock_text(secs: u64) -> String {
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    // Under an hour the minutes are not padded: `0:05`, not `00:05`.
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{}:{s:02}", secs / 60) }
}

/// A length for a notification: `25 min`, `45 s`, `1 min 30 s`.
pub fn length_text(ms: u64) -> String {
    let secs = ms / SECOND_MS;
    // The pair is (whole minutes, seconds left over); each pattern says which parts to write.
    match (secs / 60, secs % 60) {
        (0, s) => format!("{s} s"),
        (m, 0) => format!("{m} min"),
        (m, s) => format!("{m} min {s} s"),
    }
}
