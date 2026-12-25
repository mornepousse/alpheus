//! The quick panel's do-not-disturb detail: the six choices behind the row.
//!
//! It also says what a key or a click on them asks for.
//!
//! Never: write a file, run a command, start a thread, arm a timer, read a clock or a file, or panic.
//! See: docs/features/quick-settings.md, docs/decisions.md ("The do-not-disturb detail marks and opens
//!   by the current state")

use crate::layout::draw::text_row;
use crate::layout::line::Line;
use crate::panel::live::Live;
use crate::panel::quick::{moved, nav};
use crate::panel::quick_action::QuickAction;
use alpheus_bar::input::button::Button;
use alpheus_bar::layout::grid::Grid;
use alpheus_bar::layout::grid::style::Style;
use alpheus_common::dnd::choices::{CHOICES, DndChoice, label, marked};
use alpheus_surface::keys::key::Key;

/// The entry `open` falls back on when the state marks none, or `Off`: `30 minutes`.
const DEFAULT_AT: usize = 1;

/// The open detail's own state.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DndDetail {
    pub open: bool,
    pub selected: usize,
}

impl DndDetail {
    /// Opened on the ● entry, else on `30 minutes` (also when that entry is `Off`: nothing to turn off).
    pub fn open(&mut self, live: &Live) {
        self.open = true;
        self.selected = match marked(live.dnd, live.dnd_end, live.config.dnd_until_hm()) {
            // Entry 0 is `Off`: nothing to turn off, so the fallback is chosen instead.
            Some(i) if i != 0 => i,
            _ => DEFAULT_AT,
        };
    }

    /// The header, a separator, the six entries.
    pub fn lines(&self) -> Vec<Line> {
        let mut lines = vec![Line::DndHeader, Line::Separator];
        lines.extend((0..CHOICES.len()).map(Line::DndChoice));
        lines
    }

    /// ↑ ↓ Home End move; Enter applies the entry, Esc and ← go back; Space and the rest do nothing.
    pub fn key(&mut self, _live: &Live, k: Key) -> QuickAction {
        match k {
            Key::Escape | Key::Left => {
                self.open = false;
                QuickAction::Redraw
            }
            Key::Enter => self.apply(self.selected),
            _ => match nav(k, Some(self.selected), CHOICES.len()) {
                Some(to) => moved(&mut self.selected, to),
                None => QuickAction::Nothing,
            },
        }
    }

    /// A left press: the header goes back, an entry applies. The right button does nothing.
    pub fn press(&mut self, _live: &Live, line: Line, b: Button) -> QuickAction {
        match (line, b) {
            (Line::DndHeader, Button::Left) => {
                self.open = false;
                QuickAction::Redraw
            }
            (Line::DndChoice(i), Button::Left) => self.apply(i),
            _ => QuickAction::Nothing,
        }
    }

    /// The entry chosen: the detail closes (the panel is back on its row), the wiring applies it.
    fn apply(&mut self, i: usize) -> QuickAction {
        let Some(c) = CHOICES.get(i).copied() else { return QuickAction::Nothing };
        self.selected = i;
        self.open = false;
        QuickAction::Dnd(c)
    }

    /// One line as drawn.
    pub fn draw(&self, g: &mut Grid, live: &Live, line: Line) {
        let until = live.config.dnd_until_hm();
        match line {
            Line::DndHeader => {
                // The end of a timed do-not-disturb, in two digits ("until 07:05"), else nothing.
                let right = match live.dnd_end {
                    Some((h, m)) => format!("until {h:02}:{m:02}"),
                    None => String::new(),
                };
                text_row(g, None, "‹ Do not disturb", &right, Style::MUTED, false);
            }
            Line::DndChoice(i) => {
                let Some(c) = CHOICES.get(i) else { return };
                let mark = if marked(live.dnd, live.dnd_end, until) == Some(i) { '●' } else { ' ' };
                text_row(g, Some(mark), &label(*c, until), "", Style::NORMAL, self.selected == i);
            }
            _ => {}
        }
    }
}

/// The log's word for `c`: `off`, `on`, `for N min`, `until HH:MM`.
pub fn dnd_word(c: DndChoice, until: (u32, u32)) -> String {
    match c {
        DndChoice::Off => "off".into(),
        DndChoice::For(s) => format!("for {} min", s / 60),
        DndChoice::Until => format!("until {:02}:{:02}", until.0, until.1),
        DndChoice::Untimed => "on".into(),
    }
}
