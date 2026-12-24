//! `Calendar`, what the calendar popup shows: one month as rows of cells.

use crate::calendar::{
    dates::{civil_from_days, days_from_civil, iso_week},
    locale::MONDAY,
    month::Month,
};
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::{Grid, text_width};
use alpheus_base::sys::clock::{LocalTime, MONTHS, SHORT_DAYS};

/// Cells of a day number ("dd", right-aligned).
const DAY_CELLS: u16 = 2;

/// Cells of one day's column: the day number and the gap after it.
const COLUMN: u16 = 3;

/// The week number column ("41 ") before the days.
const WEEK_CELLS: u16 = 3;

/// What the calendar popup shows.
pub struct Calendar {
    /// The month on screen.
    pub shown: Month,
    /// (year, month, day) of today.
    pub today: (i32, u8, u8),
    /// The first day of the week, 0 = Sunday.
    pub first_day: u8,
    /// Whether the ISO week numbers show on the left of the days.
    pub week_numbers: bool,
}

impl Calendar {
    /// "2026-10": the shown month, for the log.
    pub fn month_text(&self) -> String {
        format!("{}-{:02}", self.shown.year, self.shown.month)
    }

    /// A calendar open on today's month. `first_day` is taken modulo 7, so any value is safe.
    pub fn new(today: &LocalTime, first_day: u8, week_numbers: bool) -> Calendar {
        Calendar { shown: Month::of(today), today: (today.year, today.month, today.day), first_day: first_day % 7, week_numbers }
    }

    /// `months` forward (negative: back); true if the shown month changed.
    pub fn scroll(&mut self, months: i32) -> bool {
        let before = self.shown;
        self.shown = self.shown.add(months);
        self.shown != before
    }

    /// Content size in cells (no frame): 20 wide (+3 with week numbers), 3 + the shown month's
    /// weeks rows (title, weekdays, 4 to 6 weeks, the keys).
    pub fn size(&self) -> (u16, u16) {
        // Seven columns, the last one without its gap, and the week numbers' column when shown.
        let week_column = if self.week_numbers { WEEK_CELLS } else { 0 };
        (7 * COLUMN - 1 + week_column, 3 + self.weeks() as u16)
    }

    /// The week rows of the shown month: the cells before the 1st plus its days, rounded up to
    /// whole weeks (4 for a February starting on the week's first day, up to 6).
    fn weeks(&self) -> usize {
        let shown = Month { year: self.shown.year, month: self.shown.month.clamp(1, 12) };
        let offset = usize::from((shown.first_weekday() + 7 - self.first_day % 7) % 7);
        (offset + usize::from(shown.days())).div_ceil(7)
    }

    /// The content rows, each `size().0` wide (`list::padded` adds the pad cells, the painter the
    /// frame): the title "October 2026" centred in BOLD_ACCENT, the weekday initials MUTED rotated
    /// to `first_day`, the days NORMAL, today ACTIVE (on accent_container, like the active
    /// workspace), the days of other months blank, and the ISO week numbers MUTED on the left: the
    /// week of the row's Monday (see docs/decisions.md, "Calendar week numbers are ISO 8601"), on
    /// rows holding a day of the month.
    pub fn render(&self) -> Vec<Grid> {
        /// The popup's keys, dim on its last row.
        const KEYS: &str = "← → month";
        // `shown` and `first_day` are public: a caller (or a test) may set them to anything
        // representable, so `render` normalises its own copies rather than trusting them. An
        // out-of-range month would index MONTHS out of bounds, and an out-of-range first_day
        // would overflow the u8 arithmetic below.
        let shown = Month { year: self.shown.year, month: self.shown.month.clamp(1, 12) };
        let first_day = self.first_day % 7;
        let (width, _) = self.size();
        let left = if self.week_numbers { WEEK_CELLS } else { 0 };
        let weeks = self.weeks();
        let mut rows = Vec::with_capacity(3 + weeks);
        let mut title = Grid::empty(width);
        let text = format!("{} {}", MONTHS[usize::from(shown.month) - 1], shown.year);
        // Centred: half of the room left over goes on the left (`saturating_sub` stops at 0 for a
        // title wider than the grid).
        title.write(width.saturating_sub(text_width(&text)) / 2, width, &text, Style::BOLD_ACCENT);
        rows.push(title);
        let mut weekdays = Grid::empty(width);
        for c in 0..7u16 {
            let day = usize::from((first_day + c as u8) % 7);
            // The first two letters of the day's short name.
            weekdays.write(left + c * COLUMN, width, &SHORT_DAYS[day][..2], Style::MUTED);
        }
        rows.push(weekdays);
        let first = days_from_civil(shown.year, shown.month, 1);
        // Cells before the 1st: how far it lies from the week's first day.
        let offset = i64::from((shown.first_weekday() + 7 - first_day) % 7);
        // Which column Monday is in: the week number of a row is that of its Monday.
        let monday_column = i64::from((MONDAY + 7 - first_day) % 7);
        let days = i64::from(shown.days());
        for r in 0..weeks as i64 {
            let mut g = Grid::empty(width);
            let row_start = r * 7 - offset; // days after the 1st of the row's first cell
            if self.week_numbers && row_start + 6 >= 0 && row_start < days {
                let (y, m, d) = civil_from_days(first + row_start + monday_column);
                g.write(0, DAY_CELLS, &format!("{:>2}", iso_week(y, m, d)), Style::MUTED);
            }
            for c in 0..7i64 {
                let n = row_start + c + 1;
                if !(1..=days).contains(&n) {
                    continue;
                }
                let is_today = (shown.year, shown.month, n as u8) == self.today;
                let style = if is_today { Style::ACTIVE } else { Style::NORMAL };
                let x = left + c as u16 * COLUMN;
                g.write(x, x + DAY_CELLS, &format!("{n:>2}"), style);
            }
            rows.push(g);
        }
        // The month keys, said where they work: the popup is the only place they apply.
        let mut keys = Grid::empty(width);
        keys.write(width.saturating_sub(text_width(KEYS)) / 2, width, KEYS, Style::MUTED);
        rows.push(keys);
        rows
    }
}
