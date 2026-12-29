//! What the keys do on the Settings tab: change page, activate, toggle, adjust a row.

use crate::app::center::App;
use crate::app::center::tabs::settings::setting_item::SettingItem;
use crate::app::center::tabs::settings::settings_op::SettingsOp;
use crate::app::center::tabs::settings::{chooser_next, edit, lists, rows, rules, step};
use crate::run::worker::op::Op;
use alpheus_common::settings::keys::page::Page;
use alpheus_common::settings::keys::widget::Widget;

impl App {
    /// The tab's keys that have no `Action` of their own: Ctrl+PageUp and Ctrl+PageDown change page
    /// from anywhere in the tab.
    pub(crate) fn settings_key(&mut self, e: ratatui::crossterm::event::KeyEvent) -> bool {
        use ratatui::crossterm::event::{KeyCode, KeyModifiers};
        if self.tab != crate::state::tab::Tab::Settings {
            return false;
        }
        let by = match e.code {
            KeyCode::PageUp if e.modifiers.contains(KeyModifiers::CONTROL) => -1,
            KeyCode::PageDown if e.modifiers.contains(KeyModifiers::CONTROL) => 1,
            _ => return self.settings_delete_key(e),
        };
        self.go_settings_page(self.settings.page_by(by));
        true
    }

    /// Shows another page, the cursor back on its top.
    pub(crate) fn go_settings_page(&mut self, page: Page) {
        if page != self.settings.page {
            self.settings.set_page(page);
            self.focus = 0;
        }
    }

    /// Enter (or a click) on the focused item.
    pub(in crate::app) fn settings_activate(&mut self, item: &SettingItem) {
        match item {
            SettingItem::Row(path) => self.settings_row_activate(path),
            SettingItem::Entry(path, at) => lists::activate_entry(self, path, *at),
            SettingItem::Add(path) => lists::open_add(self, path),
            SettingItem::ResetPage => {
                // The daemon says first whether the reset restarts it: the box words it so.
                self.send_op(Op::Settings(SettingsOp::CheckResetPage(self.settings.page)));
            }
            SettingItem::ShowToml => self.settings_show_toml(),
        }
    }

    /// Space: a switch flips and a word of a list toggles; no other row takes it.
    pub(in crate::app) fn settings_toggle(&mut self, item: &SettingItem) {
        let flips = match item {
            SettingItem::Row(p) => alpheus_common::settings::keys::key(p).is_some_and(|k| matches!(k.widget, Widget::Switch)),
            SettingItem::Entry(p, _) => alpheus_common::settings::keys::key(p).is_some_and(|k| matches!(k.widget, Widget::Words { .. })),
            _ => false,
        };
        if flips {
            self.settings_activate(item);
        }
    }

    fn settings_row_activate(&mut self, path: &'static str) {
        let Some(key) = alpheus_common::settings::keys::key(path) else { return };
        let Some(shown) = self.settings.rows.iter().find(|r| r.key.path == path).map(|r| r.value.clone()) else { return };
        match key.widget {
            Widget::Switch => self.settings_send(key, rows::switch_value(&shown)),
            Widget::Chooser(_) => {
                let word = self.settings.choice.take().filter(|(p, _)| *p == path).map_or(shown, |(_, w)| w);
                self.settings_send(key, rows::chooser_value(key, &word));
                self.settings.rebuild();
            }
            Widget::Text { .. } | Widget::Path => edit::open(self, key),
            Widget::Words { .. } | Widget::Strings { .. } | Widget::Rules | Widget::NightLight => {
                self.settings.open = (self.settings.open != Some(path)).then_some(path);
            }
            _ => {}
        }
    }

    /// ←/→ and -/+ on the focused item: a slider steps, a chooser moves; anything else changes
    /// page, the way the page rail does.
    pub(in crate::app) fn settings_adjust(&mut self, item: &SettingItem, dir: i32) {
        let dir = dir.signum() as i8;
        if let SettingItem::Entry(rules::KEY, at) = item {
            return rules::adjust(self, *at, dir);
        }
        if let SettingItem::Entry(path, at) = item {
            // The arrows step a field of the night light's group; any other entry leaves them to the page.
            if lists::adjust_entry(self, path, *at, dir) {
                return;
            }
        }
        let Some(key) = self.focused_key().filter(|_| matches!(item, SettingItem::Row(_))) else {
            return self.go_settings_page(self.settings.page_by(isize::from(dir)));
        };
        let Some(shown) = self.settings.rows.iter().find(|r| r.key.path == key.path).map(|r| r.value.clone()) else { return };
        match key.widget {
            Widget::Slider { .. } => {
                if let Some(next) = step(key, &shown, dir) {
                    self.settings_send(key, next);
                }
            }
            Widget::Chooser(_) => {
                if let Some(word) = chooser_next(key, &shown, dir) {
                    self.settings.choice = Some((key.path, word));
                    self.settings.rebuild();
                }
            }
            _ => self.go_settings_page(self.settings.page_by(isize::from(dir))),
        }
    }

    /// The `Settings` actions that the key table gives other meanings elsewhere: `r` (Reset here,
    /// restart a unit on Diagnostics) and the two that move a row.
    pub(in crate::app) fn settings_action(&mut self, a: crate::state::intent::action::Action) -> bool {
        use crate::state::intent::action::Action;
        match a {
            Action::UnitRestart => self.settings_reset(),
            Action::MoveUp => lists::move_focused(self, true),
            Action::MoveDown => lists::move_focused(self, false),
            _ => return false,
        }
        true
    }
}
