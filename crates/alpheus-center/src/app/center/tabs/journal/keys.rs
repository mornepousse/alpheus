//! What the keys and the wheel do on the journal view: filter, unit picker, priority, follow, scroll.

use crate::app::center::App;
use crate::app::center::tabs::journal::WHEEL;
use crate::app::center::tabs::journal::load::Load;
use crate::app::center::tabs::journal::picker::Picker;
use crate::run::worker::diag_read::DiagRead;
use crate::run::worker::request::Request;
use crate::state::intent::action::Action;
use crate::state::tab::Tab;
use alpheus_common::diagnostics::query::preset::Preset;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

impl App {
    /// Keys of the journal view that need more than an action of the key table: the filter and
    /// the picker take text, and `u`, `p`, `f`, `/` and the scrolling keys are the view's own.
    /// False for anything else, which goes on to the key table (Esc back, `q`, the tabs…).
    pub(crate) fn journal_key(&mut self, e: KeyEvent) -> bool {
        if self.tab != Tab::Diagnostics || e.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) {
            return false;
        }
        // What the key table says, before the view is borrowed: scrolling goes through it (so the
        // Dvorak keys and a user's own keys scroll), and the view's own letters give way to any
        // binding of the user's.
        let action = self.keymap.lookup(&e);
        let Some(j) = self.journal_view() else { return false };
        if j.picker.is_some() {
            self.picker_key(e);
            return true;
        }
        if j.filter_editing {
            j.edit_filter(e.code);
            return true;
        }
        let shown = j.visible().len();
        let page = j.page.get().max(2) - 1;
        match (e.code, action) {
            (KeyCode::Esc, _) if !j.filter.is_empty() => {
                j.filter.clear();
                j.set_offset(0);
            }
            (KeyCode::Char('/'), _) => j.filter_editing = true,
            (KeyCode::Char('u'), None) => {
                j.picker = Some(Picker::new());
                self.requests.push(Request::Diag(DiagRead::ServiceUnits));
            }
            (KeyCode::Char('p'), None) => {
                j.query.priority = j.query.priority.next();
                self.journal_reread();
            }
            (KeyCode::Char('f'), None) => {
                if j.query.since_until.is_none() {
                    j.follow = !j.follow;
                    // A read that failed stopped the follow: asking for it again reads again.
                    if j.follow && matches!(j.load, Load::Failed(_)) {
                        self.journal_reread();
                    }
                }
            }
            (_, Some(Action::Up)) => j.scroll_by(1, shown),
            (_, Some(Action::Down)) => j.scroll_by(-1, shown),
            (_, Some(Action::PageUp)) => j.scroll_by(page as isize, shown),
            (_, Some(Action::PageDown)) => j.scroll_by(-(page as isize), shown),
            (_, Some(Action::Home)) => j.scroll_by(isize::MAX / 2, shown),
            (_, Some(Action::End)) => j.set_offset(0),
            _ => return false,
        }
        true
    }

    /// A key in the unit picker: the text filters; Up, Down and Tab choose (Tab moves down); Enter picks;
    /// Backspace on an empty text clears the unit, closes the picker and reads again; Esc closes the
    /// picker, and the whole view too when it was opened from "Logs of a service…" with no unit chosen.
    fn picker_key(&mut self, e: KeyEvent) {
        let Some(j) = self.journal_view() else { return };
        let Some(p) = j.picker.as_mut() else { return };
        let count = p.matches().len();
        match e.code {
            KeyCode::Esc => {
                j.picker = None;
                // Opened from "Logs of a service…" with no unit chosen: nothing to show here.
                if j.query.unit.is_none() && j.query.preset == Preset::ServiceLogs && j.load == Load::Idle {
                    self.close_diag_view();
                }
            }
            KeyCode::Up => p.selected = p.selected.saturating_sub(1),
            KeyCode::Down | KeyCode::Tab => p.selected = (p.selected + 1).min(count.saturating_sub(1)),
            KeyCode::Enter => {
                let chosen = p.matches().get(p.selected).map(|&(s, u)| (*s, u.clone()));
                if let Some(unit) = chosen {
                    j.query.unit = Some(unit);
                    j.picker = None;
                    self.journal_reread();
                }
            }
            KeyCode::Backspace if p.query.is_empty() => {
                // Backspace on nothing clears the unit.
                j.query.unit = None;
                j.picker = None;
                self.journal_reread();
            }
            KeyCode::Backspace => {
                p.query.pop();
                p.selected = 0;
            }
            KeyCode::Char(c) => {
                p.query.push(c);
                p.selected = 0;
            }
            _ => {}
        }
    }

    /// The wheel over the journal view: up goes towards the past. True when it was the view's.
    pub(crate) fn journal_wheel(&mut self, dir: i32) -> bool {
        let Some(j) = self.journal_view() else { return false };
        let shown = j.visible().len();
        j.scroll_by(if dir > 0 { WHEEL as isize } else { -(WHEEL as isize) }, shown);
        true
    }
}
