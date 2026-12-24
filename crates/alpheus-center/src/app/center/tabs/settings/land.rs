//! The palette's settings: every key is an entry named by its label, and choosing one opens the
//! tab on its page with the cursor on its row.

use crate::app::center::App;
use crate::app::center::tabs::settings::setting_item::SettingItem;
use crate::state::item::Item;
use crate::state::tab::Tab;
use alpheus_common::settings::keys::key;
use alpheus_common::settings::keys::page::Page;
use std::time::Instant;

impl App {
    /// Shows the setting `path`: Appearance's own rows on that tab, the others on their page of
    /// Settings with the cursor on the row (on the page's top while the rows are still loading).
    pub(crate) fn land_on_setting(&mut self, path: &'static str, now: Instant) {
        let Some(k) = key(path) else { return };
        if k.page == Page::Appearance {
            self.go_tab(Tab::Appearance, now);
            return;
        }
        self.go_tab(Tab::Settings, now);
        self.go_settings_page(k.page);
        if let Some(i) = self.items().iter().position(|i| *i == Item::Setting(SettingItem::Row(path))) {
            self.focus = i;
        }
    }
}
