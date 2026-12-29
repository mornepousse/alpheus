//! The Diag overview's rows, the views opened over it, and what Enter or a click on a row does.

use crate::app::center::App;
use crate::app::center::tabs::diagnostics::diag_item::DiagItem;
use crate::app::center::tabs::diagnostics::view::View;
use crate::diagnostics::query::JournalQuery;
use crate::diagnostics::query::scope::Scope;
use crate::state::item::Item;
use alpheus_common::diagnostics::query::preset::Preset;

impl App {
    /// The overview's focusable rows, in the order the view draws them. A section whose tool is
    /// missing has none.
    pub(crate) fn diag_items(&self) -> Vec<Item> {
        if self.diag.view != View::Overview {
            return Vec::new();
        }
        let d = &self.diag;
        let mut v: Vec<DiagItem> = Vec::new();
        // A health row is focusable only while it fails.
        for (i, row) in self.health_rows().iter().enumerate() {
            if !row.ok {
                v.push(DiagItem::HealthRow(i));
            }
        }
        for (scope, section) in [(Scope::System, &d.failed_system), (Scope::User, &d.failed_user)] {
            if !section.missing() {
                v.extend(section.list().iter().map(|u| DiagItem::Failed(scope, u.unit.clone())));
            }
        }
        for (scope, section) in [(Scope::System, &d.loops_system), (Scope::User, &d.loops_user)] {
            if !section.missing() {
                v.extend(section.list().iter().map(|l| DiagItem::Loop(scope, l.unit.clone())));
            }
        }
        if !d.crashes.missing() {
            v.extend((0..d.crashes.list().len()).map(DiagItem::Crash));
        }
        if !d.boot.is_failed() {
            v.push(DiagItem::Boot);
        }
        v.extend(Preset::ALL.map(DiagItem::Preset));
        v.push(DiagItem::Report);
        v.into_iter().map(Item::Diag).collect()
    }

    /// Opens a view over the overview, remembering the overview's selection.
    pub(in crate::app) fn open_diag_view(&mut self, view: View) {
        self.diag.saved_focus = self.focus;
        self.focus = 0;
        self.diag.view = view;
        self.diag.touched = false;
    }

    /// Esc in a view: back to the overview, its selection where it was.
    pub(in crate::app) fn close_diag_view(&mut self) {
        self.diag.view = View::Overview;
        self.diag.touched = true; // the selection is where the person left it
        self.focus = self.diag.saved_focus;
        self.clamp_focus();
    }

    /// A key was pressed on the tab.
    pub(crate) fn diag_touch(&mut self) {
        self.diag.touched = true;
    }

    /// Enter on an overview row.
    pub(crate) fn diag_activate(&mut self, item: DiagItem) {
        let lines = self.config.diagnostics.journal_lines;
        match item {
            DiagItem::HealthRow(_) => {}
            DiagItem::Failed(scope, unit) | DiagItem::Loop(scope, unit) => {
                self.journal_open(JournalQuery { unit: Some((scope, unit)), ..JournalQuery::new(Preset::ServiceLogs, lines) });
            }
            DiagItem::Crash(i) => {
                let Some(c) = self.diag.crashes.list().get(i) else { return };
                let secs = c.time_us / 1_000_000;
                self.journal_open(JournalQuery {
                    since_until: Some((secs.saturating_sub(60), secs.saturating_add(5))),
                    ..JournalQuery::new(Preset::ServiceLogs, lines)
                });
            }
            DiagItem::Boot => self.boot_open(),
            DiagItem::Preset(p) => self.journal_open(JournalQuery::new(p, lines)),
            DiagItem::Report => self.report_open(),
        }
    }

    /// A click on an overview row. A unit is selected first (its keys then apply), and a second
    /// click opens its journal; the other rows act at once. True when it was handled here.
    pub(crate) fn diag_click(&mut self, i: usize) -> bool {
        let was = self.focus == i && self.diag.touched;
        self.diag.touched = true;
        self.focus = i;
        match self.focused() {
            Some(Item::Diag(DiagItem::HealthRow(_))) => {}
            Some(Item::Diag(item @ (DiagItem::Failed(..) | DiagItem::Loop(..)))) => {
                if was {
                    self.diag_activate(item);
                }
            }
            Some(Item::Diag(item)) => self.diag_activate(item),
            _ => return false,
        }
        true
    }
}
