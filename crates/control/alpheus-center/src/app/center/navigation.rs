//! Which tab is shown and which item has the focus: switching tabs, moving the focus, the search.

use super::App;
use super::tabs::{appearance, bluetooth, diagnostics, displays, home, network, power, sound};
use crate::fuzzy;
use crate::run::worker::op::Op;
use crate::run::worker::request::Request;
use crate::state::item::Item;
use crate::state::search::Search;
use crate::state::tab::Tab;
use std::time::Instant;

impl App {
    /// Shows tab `t` (the focus goes back to the top and the search is cleared) and reads it.
    pub fn go_tab(&mut self, t: Tab, now: Instant) {
        if t != self.tab {
            if self.tab == Tab::Displays {
                // The user moved on: a profile still waiting is not applied behind their back.
                self.displays.queued_profile = None;
            }
            if self.tab == Tab::Diagnostics {
                self.diag.view = diagnostics::view::View::Overview; // a view does not wait behind another tab
            }
            self.tab = t;
            self.focus = 0;
            self.search = Search::default();
            if t == Tab::Appearance {
                self.appearance_open();
            }
            if t == Tab::Network {
                self.requests.push(Request::Do(Op::WifiRescan));
            }
            if t == Tab::Diagnostics {
                self.diag.touched = false; // the first click on a returning visit only selects
                self.diagnostics_reads();
            }
        }
        // The journal view reads for itself: a tab key pressed on it queues nothing behind it.
        if !self.diagnostics_refresh_held() {
            self.refresh_tab(now);
        }
    }

    /// The focusable items of the shown tab, in drawing order: each tab's own file builds its list.
    pub fn items(&self) -> Vec<Item> {
        match self.tab {
            Tab::Home => home::items(self),
            Tab::Sound => sound::items(self),
            Tab::Network => network::items(self),
            Tab::Bluetooth => bluetooth::items(self),
            Tab::Power => power::items(&self.session, &self.data.battery),
            Tab::Appearance => appearance::items(),
            Tab::Diagnostics => self.diag_items(),
            Tab::Displays => displays::items(self),
            Tab::Settings => self.settings.items(),
        }
    }

    /// The item under the focus, if the tab has any.
    pub fn focused(&self) -> Option<Item> {
        self.items().get(self.focus).cloned()
    }

    /// Moves the focus by `delta` items and stops at the first or the last.
    pub(crate) fn move_focus(&mut self, delta: i32) {
        let n = self.items().len() as i32;
        self.focus = if n == 0 { 0 } else { (self.focus as i32 + delta).clamp(0, n - 1) as usize };
    }

    /// Brings the focus back inside the list when the list has become shorter.
    pub(crate) fn clamp_focus(&mut self) {
        let n = self.items().len();
        if self.focus >= n {
            self.focus = n.saturating_sub(1);
        }
    }

    /// Whether `label` passes the search (everything does while the search is empty).
    pub fn matches_search(&self, label: &str) -> bool {
        self.search.text.is_empty() || fuzzy::score(&self.search.text, label).is_some()
    }
}
