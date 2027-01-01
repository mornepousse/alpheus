//! `Calendar`, what the calendar popup shows: one month as rows of cells, plus optional local
//! `.ics` agenda events and world clocks below the grid.

use crate::calendar::{
    dates::{civil_from_days, days_from_civil, iso_week, weekday},
    ics::{Agenda, DayEvent, load_calendars},
    locale::MONDAY,
    month::Month,
    zones::{LoadedZone, WorldClock, load_zones},
};
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::truncate::truncate;
use alpheus_bar::layout::grid::{Grid, text_width};
use alpheus_bar::widgets::boxed::{Boxed, padded};
use alpheus_base::sys::clock::{LocalTime, MONTHS, SHORT_DAYS, SHORT_MONTHS};
use std::collections::BTreeMap;

/// Cells of a day number ("dd", right-aligned).
const DAY_CELLS: u16 = 2;

/// Cells of one day's column: the day number and the gap after it.
const COLUMN: u16 = 3;

/// The week number column ("41 ") before the days.
const WEEK_CELLS: u16 = 3;

/// Minimum content width when world clocks are shown without an agenda.
const ZONES_MIN_WIDTH: u16 = 24;

/// Minimum content width when the local `.ics` agenda is enabled.
const AGENDA_MIN_WIDTH: u16 = 30;

/// Maximum events printed for the selected day before a `"+N more"` summary row.
const MAX_SHOWN_EVENTS: usize = 6;

/// Column width of the event time prefix (`"09:30 "` or `"all   "`).
const TIME_PREFIX_CELLS: u16 = 6;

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
    /// World clock zones loaded at popup open (dropped at close).
    zones: Vec<LoadedZone>,
    /// Current resolved world clocks.
    world_clocks: Vec<WorldClock>,
    /// Whether `[clock] calendars` was configured for this popup.
    has_agenda: bool,
    /// Local `.ics` events loaded at popup open (dropped at close).
    agenda: Agenda,
    /// Events overlapping `shown`, expanded on open and on each month change.
    month_events: BTreeMap<u8, Vec<DayEvent>>,
    /// Selected day `(year, month, day)` when `has_agenda` is true.
    selected: Option<(i32, u8, u8)>,
}

impl Calendar {
    /// "2026-10": the shown month, for the log.
    pub fn month_text(&self) -> String {
        format!("{}-{:02}", self.shown.year, self.shown.month)
    }

    /// A calendar open on today's month, with no world clocks and no agenda. `first_day` is taken
    /// modulo 7, so any value is safe.
    pub fn new(today: &LocalTime, first_day: u8, week_numbers: bool) -> Calendar {
        Calendar {
            shown: Month::of(today),
            today: (today.year, today.month, today.day),
            first_day: first_day % 7,
            week_numbers,
            zones: Vec::new(),
            world_clocks: Vec::new(),
            has_agenda: false,
            agenda: Agenda::default(),
            month_events: BTreeMap::new(),
            selected: None,
        }
    }

    /// Opens a calendar with optional `[clock] zones` and `[clock] calendars`, read from disk at
    /// this open and dropped when the popup closes.
    pub fn open(
        today: &LocalTime,
        unix_secs: i64,
        first_day: u8,
        week_numbers: bool,
        zone_specs: &[String],
        calendar_paths: &[String],
    ) -> Calendar {
        let zones = if zone_specs.is_empty() { Vec::new() } else { load_zones(zone_specs) };
        let has_agenda = !calendar_paths.is_empty();
        let agenda = if has_agenda { load_calendars(calendar_paths) } else { Agenda::default() };
        Calendar::with_loaded(today, unix_secs, first_day, week_numbers, zones, has_agenda, agenda)
    }

    /// Builds a calendar from already-loaded zones and agenda (pure: no disk reads).
    pub fn with_loaded(
        today: &LocalTime,
        unix_secs: i64,
        first_day: u8,
        week_numbers: bool,
        zones: Vec<LoadedZone>,
        has_agenda: bool,
        agenda: Agenda,
    ) -> Calendar {
        let shown = Month::of(today);
        let today_tuple = (today.year, today.month, today.day);
        let world_clocks = zones.iter().map(|z| z.resolve(unix_secs, today_tuple)).collect();
        let (month_events, selected) =
            if has_agenda { (agenda.events_for_month(shown), Some(today_tuple)) } else { (BTreeMap::new(), None) };
        Calendar {
            shown,
            today: today_tuple,
            first_day: first_day % 7,
            week_numbers,
            zones,
            world_clocks,
            has_agenda,
            agenda,
            month_events,
            selected,
        }
    }

    /// Selected date `(year, month, day)` when the local agenda is enabled.
    pub fn selected(&self) -> Option<(i32, u8, u8)> {
        self.selected
    }

    /// `months` forward (negative: back); true if the shown month changed.
    pub fn scroll(&mut self, months: i32) -> bool {
        let before = self.shown;
        self.shown = self.shown.add(months);
        if self.shown == before {
            return false;
        }
        if self.has_agenda {
            self.month_events = self.agenda.events_for_month(self.shown);
            self.selected = if (self.shown.year, self.shown.month) == (self.today.0, self.today.1) {
                Some(self.today)
            } else {
                Some((self.shown.year, self.shown.month, 1))
            };
        }
        true
    }

    /// Moves the selected day by `delta` days (crossing months when needed). Returns false when
    /// the agenda is not enabled or `delta` is 0.
    pub fn step_day(&mut self, delta: i32) -> bool {
        if !self.has_agenda || delta == 0 {
            return false;
        }
        let (y, m, d) = self.selected.unwrap_or(self.today);
        let next_days = days_from_civil(y, m, i32::from(d)).saturating_add(i64::from(delta));
        let (ny, nm, next_day) = civil_from_days(next_days);
        let picked = (ny, nm, next_day);
        if self.selected == Some(picked) {
            return false;
        }
        self.selected = Some(picked);
        let next_month = Month { year: ny, month: nm };
        if self.shown != next_month {
            self.shown = next_month;
            self.month_events = self.agenda.events_for_month(self.shown);
        }
        true
    }

    /// Returns to today's month (and selects today when the agenda is enabled); true if anything
    /// changed.
    pub fn jump_today(&mut self) -> bool {
        let target_month = Month { year: self.today.0, month: self.today.1.clamp(1, 12) };
        let target_sel = self.has_agenda.then_some(self.today);
        if self.shown == target_month && self.selected == target_sel {
            return false;
        }
        if self.shown != target_month {
            self.shown = target_month;
            if self.has_agenda {
                self.month_events = self.agenda.events_for_month(self.shown);
            }
        }
        self.selected = target_sel;
        true
    }

    /// Selects the day drawn at content cell `(col, row)` (without `padded`'s 1-cell margin).
    /// Returns true if the selection changed.
    pub fn select_at(&mut self, col: u16, row: u16) -> bool {
        if !self.has_agenda {
            return false;
        }
        let weeks = self.weeks();
        if row < 2 || usize::from(row - 2) >= weeks {
            return false;
        }
        let shown = self.normalized_shown();
        let first_day = self.first_day % 7;
        let left = self.grid_left() + if self.week_numbers { WEEK_CELLS } else { 0 };
        if col < left {
            return false;
        }
        let rel = col - left;
        let c = rel / COLUMN;
        if c >= 7 || rel % COLUMN >= DAY_CELLS {
            return false;
        }
        let offset = i64::from((shown.first_weekday() + 7 - first_day) % 7);
        let r = i64::from(row - 2);
        let n = r * 7 - offset + i64::from(c) + 1;
        let days = i64::from(shown.days());
        if !(1..=days).contains(&n) {
            return false;
        }
        let picked = (shown.year, shown.month, n as u8);
        if self.selected == Some(picked) {
            return false;
        }
        self.selected = Some(picked);
        true
    }

    /// Updates today and the world clocks on a bar clock tick. Returns true only when today or a
    /// displayed world clock minute actually changed.
    pub fn refresh_clock(&mut self, now: &LocalTime, unix_secs: i64) -> bool {
        let new_today = (now.year, now.month, now.day);
        let new_clocks: Vec<WorldClock> = self.zones.iter().map(|z| z.resolve(unix_secs, new_today)).collect();
        if new_today == self.today && new_clocks == self.world_clocks {
            return false;
        }
        self.today = new_today;
        self.world_clocks = new_clocks;
        true
    }

    /// Content size in cells (no frame): 20 wide (+3 with week numbers, widened to 24 for world
    /// clocks or 30 for the agenda), 3 + the shown month's weeks rows plus any agenda and world
    /// clock sections.
    pub fn size(&self) -> (u16, u16) {
        let width = self.content_width();
        let mut height = 3 + self.weeks() as u16;
        if self.has_agenda {
            // Separator row + date header + event rows (at least 1 for "No events").
            height = height.saturating_add(2 + self.agenda_row_count() as u16);
        }
        if !self.world_clocks.is_empty() {
            // Separator row + one row per zone.
            height = height.saturating_add(1 + self.world_clocks.len() as u16);
        }
        (width, height)
    }

    /// Row indices of the blank separator rows drawn as 1 px horizontal rules in `render_boxed`.
    pub fn separators(&self) -> Vec<usize> {
        let mut seps = Vec::new();
        let mut row = 2 + self.weeks();
        if self.has_agenda {
            seps.push(row);
            row += 2 + self.agenda_row_count();
        }
        if !self.world_clocks.is_empty() {
            seps.push(row);
        }
        seps
    }

    /// Content rows wrapped in `padded` with horizontal separator rules between sections.
    pub fn render_boxed(&self) -> Boxed {
        let mut b = padded(&self.render());
        b.separators = self.separators();
        b
    }

    fn normalized_shown(&self) -> Month {
        Month { year: self.shown.year, month: self.shown.month.clamp(1, 12) }
    }

    fn grid_width(&self) -> u16 {
        let week_column = if self.week_numbers { WEEK_CELLS } else { 0 };
        7 * COLUMN - 1 + week_column
    }

    fn content_width(&self) -> u16 {
        let base = self.grid_width();
        if self.has_agenda {
            base.max(AGENDA_MIN_WIDTH)
        } else if !self.world_clocks.is_empty() {
            base.max(ZONES_MIN_WIDTH)
        } else {
            base
        }
    }

    fn grid_left(&self) -> u16 {
        self.content_width().saturating_sub(self.grid_width()) / 2
    }

    fn selected_day_events(&self) -> &[DayEvent] {
        let shown = self.normalized_shown();
        let Some((sy, sm, sd)) = self.selected else { return &[] };
        if (sy, sm) != (shown.year, shown.month) {
            return &[];
        }
        self.month_events.get(&sd).map_or(&[], Vec::as_slice)
    }

    fn agenda_row_count(&self) -> usize {
        let count = self.selected_day_events().len();
        if count == 0 {
            1
        } else if count > MAX_SHOWN_EVENTS {
            MAX_SHOWN_EVENTS + 1
        } else {
            count
        }
    }

    /// The week rows of the shown month: the cells before the 1st plus its days, rounded up to
    /// whole weeks (4 for a February starting on the week's first day, up to 6).
    fn weeks(&self) -> usize {
        let shown = self.normalized_shown();
        let offset = usize::from((shown.first_weekday() + 7 - self.first_day % 7) % 7);
        (offset + usize::from(shown.days())).div_ceil(7)
    }

    /// The content rows, each `size().0` wide (`list::padded` adds the pad cells, the painter the
    /// frame): the title "October 2026" centred in BOLD_ACCENT, the weekday initials MUTED rotated
    /// to `first_day`, the days NORMAL (ACCENT when the day has events, SELECTED for the chosen
    /// day, ACTIVE for today), the days of other months blank, optional ISO week numbers MUTED on
    /// the left, optional agenda and world clock sections separated by blank rule rows, and the
    /// dim key hint row at the foot.
    pub fn render(&self) -> Vec<Grid> {
        const KEYS_MONTH: &str = "← → month";
        const KEYS_AGENDA: &str = "← → month · ↑ ↓ day";
        // `shown` and `first_day` are public: a caller (or a test) may set them to anything
        // representable, so `render` normalises its own copies rather than trusting them. An
        // out-of-range month would index MONTHS out of bounds, and an out-of-range first_day
        // would overflow the u8 arithmetic below.
        let shown = self.normalized_shown();
        let first_day = self.first_day % 7;
        let (width, height) = self.size();
        let grid_left = self.grid_left();
        let left = grid_left + if self.week_numbers { WEEK_CELLS } else { 0 };
        let weeks = self.weeks();
        let mut rows = Vec::with_capacity(usize::from(height));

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
                g.write(grid_left, grid_left + DAY_CELLS, &format!("{:>2}", iso_week(y, m, d)), Style::MUTED);
            }
            for c in 0..7i64 {
                let n = row_start + c + 1;
                if !(1..=days).contains(&n) {
                    continue;
                }
                let day_num = n as u8;
                let date = (shown.year, shown.month, day_num);
                let style = if date == self.today {
                    Style::ACTIVE
                } else if self.has_agenda && self.selected == Some(date) {
                    Style::SELECTED
                } else if self.has_agenda && self.month_events.contains_key(&day_num) {
                    Style::ACCENT
                } else {
                    Style::NORMAL
                };
                let x = left + c as u16 * COLUMN;
                g.write(x, x + DAY_CELLS, &format!("{n:>2}"), style);
            }
            rows.push(g);
        }

        if self.has_agenda {
            self.push_agenda_rows(shown, width, &mut rows);
        }
        if !self.world_clocks.is_empty() {
            self.push_world_clock_rows(width, &mut rows);
        }

        // The keys hint, said where they work: the popup is the only place they apply.
        let keys_text = if self.has_agenda { KEYS_AGENDA } else { KEYS_MONTH };
        let mut keys = Grid::empty(width);
        keys.write(width.saturating_sub(text_width(keys_text)) / 2, width, keys_text, Style::MUTED);
        rows.push(keys);
        rows
    }

    fn push_agenda_rows(&self, shown: Month, width: u16, rows: &mut Vec<Grid>) {
        // Blank row turned into a 1 px rule by `render_boxed`.
        rows.push(Grid::empty(width));

        let (sy, sm, sd) = self.selected.unwrap_or((shown.year, shown.month, 1));
        let sm_clamped = sm.clamp(1, 12);
        let wd = usize::from(weekday(days_from_civil(sy, sm_clamped, i32::from(sd)))) % 7;
        let heading = if (sy, sm_clamped, sd) == self.today {
            format!("Today · {} {} {}", SHORT_DAYS[wd], sd, SHORT_MONTHS[usize::from(sm_clamped) - 1])
        } else {
            format!("{} {} {}", SHORT_DAYS[wd], sd, SHORT_MONTHS[usize::from(sm_clamped) - 1])
        };
        let mut head_row = Grid::empty(width);
        head_row.write(0, width, &truncate(&heading, width), Style::MUTED);
        rows.push(head_row);

        let events = self.selected_day_events();
        if events.is_empty() {
            let mut empty = Grid::empty(width);
            empty.write(0, width, "No events", Style::MUTED);
            rows.push(empty);
            return;
        }
        let summary_width = width.saturating_sub(TIME_PREFIX_CELLS);
        for ev in events.iter().take(MAX_SHOWN_EVENTS) {
            let mut row = Grid::empty(width);
            match ev.time {
                Some((h, m)) => {
                    row.write(0, TIME_PREFIX_CELLS, &format!("{h:02}:{m:02} "), Style::ACCENT);
                }
                None => {
                    row.write(0, TIME_PREFIX_CELLS, "all   ", Style::MUTED);
                }
            }
            let title = truncate(&ev.summary, summary_width);
            row.write(TIME_PREFIX_CELLS, width, &title, Style::NORMAL);
            rows.push(row);
        }
        if events.len() > MAX_SHOWN_EVENTS {
            let mut more = Grid::empty(width);
            let label = format!("+{} more", events.len() - MAX_SHOWN_EVENTS);
            more.write(0, width, &label, Style::MUTED);
            rows.push(more);
        }
    }

    fn push_world_clock_rows(&self, width: u16, rows: &mut Vec<Grid>) {
        // Blank row turned into a 1 px rule by `render_boxed`.
        rows.push(Grid::empty(width));

        for wc in &self.world_clocks {
            let mut row = Grid::empty(width);
            let (time_str, time_style, delta_str) = match wc.time {
                Some((h, m, 0)) => (format!("{h:02}:{m:02}"), Style::NORMAL, String::new()),
                Some((h, m, d)) => (format!("{h:02}:{m:02}"), Style::NORMAL, format!(" {d:+}d")),
                None => ("--:--".to_string(), Style::MUTED, String::new()),
            };
            let time_w = text_width(&time_str);
            let delta_w = text_width(&delta_str);
            let right_w = time_w.saturating_add(delta_w);
            let label_max = width.saturating_sub(right_w.saturating_add(1));
            let label = truncate(&wc.label, label_max);
            row.write(0, label_max, &label, Style::MUTED);
            let time_col = width.saturating_sub(right_w);
            row.write(time_col, width, &time_str, time_style);
            if !delta_str.is_empty() {
                row.write(time_col.saturating_add(time_w), width, &delta_str, Style::MUTED);
            }
            rows.push(row);
        }
    }
}
