//! `Power`, the open power menu: the selection, the keys, the pointer, the deadline and the grid it draws.

use crate::power::{
    countdown::Countdown,
    power_action::PowerAction,
    power_entry::PowerEntry,
    power_row::{PowerRow, rows},
};
use alpheus_bar::launch::confirm;
use alpheus_bar::launch::confirm::ConfirmStep;
use alpheus_bar::layout::grid::Grid;
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::tint::Tint;
use alpheus_bar::widgets::boxed::{Boxed, Shape, ShapeKind};
use alpheus_bar::widgets::row::Row;
use alpheus_bar::widgets::{boxed, list, row};
use alpheus_config::bar::bar_config::BarConfig;
use alpheus_surface::keys::key::Key;
use std::time::{Duration, Instant};

/// The rows that carry a digit capsule: 1 to 9, the keys that pick them.
pub const DIGITS: usize = 9;

/// What a digit adds to a row's cells, past its text's trailing blank: a gap outside the
/// selection band, then the capsule's three cells (blank, digit, blank).
const CAPSULE: u16 = 4;

/// The open menu's own state: dropped whole with its popup, so nothing of it outlives the menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Power {
    /// The rows shown, top to bottom; never empty.
    pub rows: Vec<PowerRow>,
    /// The selected row's index: the first at open, as in every list. None only once cleared (the
    /// pointer left a row): then ↓ selects the first, ↑ the last. See docs/decisions.md, "The first
    /// row is selected when a popup opens".
    pub selected: Option<usize>,
    /// The row that is asking ("Power off? ⏎") and the instant its question ends.
    pub question: Option<(PowerEntry, Instant)>,
    /// The row counting down before it runs ("⏻ Power off in 5 s · Esc"), if one is.
    pub counting: Option<Countdown>,
}

impl Power {
    /// The menu at open; None when there is no row (the button is not shown then).
    pub fn new(c: &BarConfig) -> Option<Power> {
        let rows = rows(c);
        if rows.is_empty() {
            return None;
        }
        Some(Power { rows, selected: Some(0), question: None, counting: None })
    }

    /// The selection on row `to`; moving it cancels the question, since the question belongs to
    /// the row that was selected when it was asked.
    fn select(&mut self, to: usize) -> PowerAction {
        if self.selected == Some(to) {
            return PowerAction::Nothing;
        }
        self.selected = Some(to);
        self.question = None;
        PowerAction::Redraw
    }

    /// ↑ ↓: with none selected yet, the last or the first row; then one step, clamped, never
    /// wrapping (`list::step`). The last argument says which rows can be selected: every row can.
    fn step(&mut self, delta: i32) -> PowerAction {
        let len = self.rows.len();
        let to = match self.selected {
            Some(i) => list::step(i, delta, len, |_| true),
            None if delta > 0 => 0,
            None => len.saturating_sub(1),
        };
        self.select(to)
    }

    /// Row `i` activated (Enter, Space, a left press): a row that does not ask runs at once; one
    /// that asks follows `confirm::ask` (asked, then confirmed by a second activation 0.4 s to
    /// 3 s later). A row with a countdown starts it where it would run (`run`). An index past the
    /// rows does nothing.
    fn activate(&mut self, i: usize, now: Instant) -> PowerAction {
        let Some(row) = self.rows.get(i) else { return PowerAction::Nothing };
        let (entry, asks, secs) = (row.entry, row.asks, row.countdown);
        if !asks {
            self.question = None;
            return self.run(entry, secs, now);
        }
        match confirm::ask(&mut self.question, entry, now) {
            ConfirmStep::Run => self.run(entry, secs, now),
            ConfirmStep::Ask => PowerAction::Redraw,
            ConfirmStep::Wait => PowerAction::Nothing,
        }
    }

    /// `entry` is to run: at once without a countdown (`secs` 0); else its countdown starts, the
    /// question gone, and only `due` runs it, at its end.
    fn run(&mut self, entry: PowerEntry, secs: u8, now: Instant) -> PowerAction {
        if secs == 0 {
            return PowerAction::RunAndClose(entry);
        }
        self.question = None;
        self.counting = Some(Countdown { entry, ends: now + Duration::from_secs(u64::from(secs)), left: secs });
        PowerAction::Redraw
    }

    /// A key: ↑ ↓ Tab Shift+Tab (and Ctrl+P, Ctrl+N) move, Enter and Space activate, Escape closes,
    /// a digit 1 to 9 selects its row and activates it (the same digit again confirms a row that
    /// asks). Any other key cancels the question. During a countdown, Escape and every other key
    /// but Enter and Space cancel it and do nothing else. `repeat` is true for the keyboard's
    /// auto-repeat, which only the moves follow (see docs/decisions.md, "A held key repeats only to
    /// move, in the power menu", "A digit picks a power row, and the same digit confirms", "The
    /// power menu's countdown lives and dies with the menu").
    pub fn key(&mut self, k: Key, repeat: bool, now: Instant) -> PowerAction {
        let moves = matches!(k, Key::Up | Key::Down | Key::Tab | Key::BackTab | Key::CtrlP | Key::CtrlN);
        if repeat && !moves {
            return PowerAction::Nothing;
        }
        // A countdown takes every key: Enter and Space do nothing (the key that confirmed must not
        // cut it short), any other cancels it, and nothing more; a second Escape then closes.
        if self.counting.is_some() {
            if matches!(k, Key::Enter | Key::Char(' ')) {
                return PowerAction::Nothing;
            }
            self.counting = None;
            return PowerAction::Redraw;
        }
        // A digit on a row: that row's own activation. Moving onto it drops another row's question
        // (`select`); the same row's question stays for its confirming press. Past the rows, a
        // digit is any other key.
        if let Key::Char(c @ '1'..='9') = k {
            let i = usize::from(c as u8 - b'1');
            if i < self.rows.len() {
                let moved = self.select(i);
                return match self.activate(i, now) {
                    PowerAction::Nothing => moved,
                    action => action,
                };
            }
        }
        // A key that is not an activation drops the question; `cancelled` remembers that one was
        // pending, so the row is drawn plain again even when the key itself changes nothing else.
        let mut cancelled = false;
        if !matches!(k, Key::Enter | Key::Char(' ')) {
            cancelled = self.question.take().is_some();
        }
        let action = match k {
            Key::Escape => PowerAction::Close,
            Key::Up | Key::BackTab | Key::CtrlP => self.step(-1),
            Key::Down | Key::Tab | Key::CtrlN => self.step(1),
            Key::Enter | Key::Char(' ') => match self.selected {
                Some(i) => self.activate(i, now),
                None => PowerAction::Nothing,
            },
            _ => PowerAction::Nothing,
        };
        if cancelled && action == PowerAction::Nothing {
            return PowerAction::Redraw;
        }
        action
    }

    /// The pointer over content row `row` (one menu row per grid row): selects it; on another row
    /// than a countdown's, that cancels the countdown. A row past the rows does nothing.
    pub fn hover(&mut self, row: u16) -> PowerAction {
        let i = usize::from(row);
        if i >= self.rows.len() {
            return PowerAction::Nothing;
        }
        if let Some(action) = self.pointer_on_countdown(i) {
            return action;
        }
        self.select(i)
    }

    /// A left press on content row `row`: selects that row and activates it. During a countdown it
    /// only cancels it (on another row, which it selects): it never runs a second row. A row past
    /// the rows does nothing.
    pub fn press(&mut self, row: u16, now: Instant) -> PowerAction {
        let i = usize::from(row);
        if i >= self.rows.len() {
            return PowerAction::Nothing;
        }
        if let Some(action) = self.pointer_on_countdown(i) {
            return action;
        }
        self.select(i);
        self.activate(i, now)
    }

    /// During a countdown, the pointer on row `i`: on the counting row, Nothing; on another, the
    /// countdown cancelled and row `i` selected (Redraw). None when nothing counts.
    fn pointer_on_countdown(&mut self, i: usize) -> Option<PowerAction> {
        let c = self.counting?;
        if self.rows.get(i).is_some_and(|r| r.entry == c.entry) {
            return Some(PowerAction::Nothing);
        }
        self.counting = None;
        self.select(i);
        Some(PowerAction::Redraw)
    }

    /// The menu's next deadline: the earlier of the question's end and the countdown's next whole
    /// second (its end, at 1 s left). The timer is armed only while this gives a time, so a menu
    /// with neither has none, and a countdown wakes it once a second.
    pub fn deadline(&self) -> Option<Instant> {
        // `map` changes what is inside a Some and leaves a None as it is; the closure takes the
        // instant out of the pair (the row asking, the end).
        let question = self.question.map(|(_, at)| at);
        // With `left` seconds drawn, the next change is `left - 1` seconds before the end.
        let tick = self.counting.map(|c| c.ends.checked_sub(Duration::from_secs(u64::from(c.left.saturating_sub(1)))).unwrap_or(c.ends));
        match (question, tick) {
            (Some(q), Some(t)) => Some(q.min(t)),
            (q, t) => q.or(t),
        }
    }

    /// At `now`: the question gone once its 3 s passed (Redraw); the countdown's row run at its end
    /// (RunAndClose, the countdown gone), or redrawn when its whole seconds left changed; else
    /// Nothing.
    pub fn due(&mut self, now: Instant) -> PowerAction {
        let mut action = if confirm::expire(&mut self.question, now) { PowerAction::Redraw } else { PowerAction::Nothing };
        if let Some(c) = self.counting.as_mut() {
            if now >= c.ends {
                let entry = c.entry;
                self.counting = None;
                return PowerAction::RunAndClose(entry);
            }
            // The seconds left, rounded up: 5 at the start, 4 once a whole second has passed.
            let rest = c.ends.saturating_duration_since(now);
            let left = u8::try_from(rest.as_secs() + u64::from(rest.subsec_nanos() > 0)).unwrap_or(u8::MAX);
            if left != c.left {
                c.left = left;
                action = PowerAction::Redraw;
            }
        }
        action
    }

    /// The menu's cells across, the same in every state so the popup keeps its size: the longest
    /// row's text (`PowerRow::text_cells`: its label, question or countdown line) after a pad
    /// cell and before a blank (both on the selection band), then the digit's gap and capsule (the
    /// first row always has one) and the pad at the right edge.
    pub fn width(&self) -> u16 {
        let text = self.rows.iter().map(PowerRow::text_cells).max().unwrap_or(0);
        1 + text + 1 + CAPSULE + 1
    }

    /// The rows, `width()` cells wide, drawn inside `boxed::boxed`'s ring as the tray menus are: the
    /// glyph in the accent then the label; the selection on a band; the row asking, its question
    /// in the warning colour instead, with no band, as the row counting down its countdown line.
    /// Rows 1 to 9 end with their digit, dim, in a
    /// capsule (`ShapeKind::Chip(Tint::Pill)`, painted under the cells by `paint_boxed`) outside
    /// the band, one pad cell from the edge.
    pub fn render(&self) -> Boxed {
        let columns = self.width() + 2;
        // In the ring's coordinates: the band and the text end before the gap; the capsule's three
        // cells follow the gap; then the pad and the ring's column.
        let band_end = columns.saturating_sub(1 + CAPSULE + 1);
        let capsule_at = band_end + 1;
        let mut out = vec![Grid::empty(columns)];
        let mut shapes = Vec::new();
        for (i, r) in self.rows.iter().enumerate() {
            let mut g = Grid::empty(columns);
            match (self.counting, self.question) {
                // The `if` after the pattern: only the row counting shows its line.
                (Some(c), _) if c.entry == r.entry => {
                    g.write(2, band_end, &r.countdown_line(c.left), Style::WARN);
                }
                // Only the row that asked shows its question.
                (_, Some((asking, _))) if asking == r.entry => {
                    g.write(2, band_end, &r.question(), Style::WARN);
                }
                _ => {
                    let row = Row {
                        icon: Some(r.glyph),
                        icon_style: Style::ACCENT,
                        text: &r.label,
                        right: "",
                        style: Style::NORMAL,
                        selected: self.selected == Some(i),
                    };
                    row::row(&mut g, 1, band_end, &row);
                }
            }
            // `char::from_digit` gives Some for 1 to 9, the rows that have a digit.
            if let Some(d) = char::from_digit(i as u32 + 1, 10).filter(|_| i < DIGITS) {
                g.write(capsule_at + 1, capsule_at + 2, &d.to_string(), Style::MUTED);
                // `boxed` drops the ring's top row and left column: the shape is in its coordinates.
                shapes.push(Shape {
                    row: i,
                    col: capsule_at - 1,
                    width: 3,
                    rows: 1,
                    kind: ShapeKind::Chip(Tint::Pill),
                    glyph: None,
                    nudge: (0, 0),
                });
            }
            out.push(g);
        }
        out.push(Grid::empty(columns));
        let mut b = boxed::boxed(&out, &[], None);
        b.shapes = shapes;
        b
    }

    /// For the log line "power menu shown (…)": the fixed rows by their `[quick]` key, the user
    /// rows as "entry N", never a name or a command, which may name the user.
    pub fn describe(&self) -> String {
        self.rows.iter().map(|r| r.entry.setting()).collect::<Vec<_>>().join(" ")
    }
}
