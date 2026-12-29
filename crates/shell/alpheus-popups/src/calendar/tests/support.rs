//! What the calendar's tests share: a today, Sunday, and the rows as a snapshot's text.

use alpheus_bar::layout::grid::Grid;
use alpheus_base::sys::clock::LocalTime;

/// Monday 5 October 2026.
pub(super) const TODAY: LocalTime = LocalTime { year: 2026, month: 10, day: 5, weekday: 1, hour: 9, minute: 30, second: 0 };

pub(super) const SUNDAY: u8 = 0;

/// The rows as text, each followed by its line of style letters, for a snapshot.
pub(super) fn snapshot(rows: &[Grid]) -> String {
    rows.iter().map(|g| format!("{}\n{}", g.text(), g.styles())).collect::<Vec<_>>().join("\n")
}
