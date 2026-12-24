//! `SettingsTab`'s methods: load a reply, rebuild the rows, change page, read a row, list the items.

use crate::app::center::tabs::settings::setting_item::SettingItem;
use crate::app::center::tabs::settings::{Entry, SettingsTab, lists, pages, rows};
use crate::state::item::Item;
use crate::state::loadable::Loadable;
use alpheus_common::settings::keys::page::Page;
use alpheus_common::settings::keys::widget::Widget;
use alpheus_common::wire::settings::SettingsBody;
use alpheus_common::wire::settings::origin::Origin;
use alpheus_common::wire::settings::row::Row;

impl SettingsTab {
    /// A reply of the daemon, or why there is none.
    pub fn load(&mut self, r: Result<SettingsBody, String>) {
        self.restarting = false;
        self.body = match r {
            Ok(b) => Loadable::Ready(b),
            Err(e) => Loadable::Failed(e),
        };
        self.rebuild();
    }

    /// The rows of the page, again, from the last reply.
    pub fn rebuild(&mut self) {
        let Loadable::Ready(body) = &self.body else {
            self.rows.clear();
            return;
        };
        self.rows = pages::rows(self.page, body);
        if let Some((path, word)) = &self.choice
            && let Some(r) = self.rows.iter_mut().find(|r| r.key.path == *path)
        {
            r.value = word.clone();
            r.tag = Some("Enter to use");
        }
    }

    /// Shows `page`; one the tab does not list is ignored.
    pub fn set_page(&mut self, page: Page) {
        if Page::LISTED.contains(&page) && page != self.page {
            self.page = page;
            self.choice = None;
            self.open = None;
            self.rebuild();
        }
    }

    /// The page `by` places along the rail, stopping at both ends.
    pub fn page_by(&self, by: isize) -> Page {
        let at = Page::LISTED.iter().position(|p| *p == self.page).unwrap_or(0);
        Page::LISTED[at.saturating_add_signed(by).min(Page::LISTED.len() - 1)]
    }

    /// The daemon's row of `path`.
    pub fn row(&self, path: &str) -> Option<&Row> {
        self.body.ready()?.rows.iter().find(|r| r.key.path == path)
    }

    /// The raw one-line TOML in effect for `path`.
    pub fn raw(&self, path: &str) -> Option<&str> {
        self.row(path).map(|r| r.value.as_str())
    }

    /// Whether the page has a value saved here (it is in the file, applied or not).
    pub fn saved_on_page(&self) -> bool {
        self.body
            .ready()
            .is_some_and(|b| b.rows.iter().any(|r| r.key.page == self.page && matches!(r.origin, Origin::Saved | Origin::Stale)))
    }

    /// Shows `value` for `path` at once, as saved, before the daemon has answered; the reply that
    /// follows the change brings the truth (and the file's own value, which this keeps).
    pub fn show(&mut self, path: &str, value: &str) {
        if let Loadable::Ready(b) = &mut self.body
            && let Some(r) = b.rows.iter_mut().find(|r| r.key.path == path)
        {
            if r.origin != Origin::Saved && r.origin != Origin::Stale && r.value != value {
                r.file_value = (r.origin == Origin::File).then(|| r.value.clone());
            }
            r.origin = Origin::Saved;
            r.value = value.to_string();
        }
        self.rebuild();
    }

    /// Why the entry `text` of the list `path` is not live: the OSD's `dnd` kind needs the
    /// notification server, which `modules` has to start.
    pub fn entry_dim(&self, path: &str, text: &str) -> Option<&'static str> {
        pages::entry_dim(self.raw("modules").map(rows::list_of).unwrap_or_default(), path, text)
    }

    /// The `at`th entry of the list `path`.
    pub fn entry(&self, path: &str, at: usize) -> Option<Entry> {
        lists::entries(alpheus_common::settings::keys::key(path)?, self.raw(path)?).into_iter().nth(at)
    }

    /// The items of the page, in drawing order.
    pub fn items(&self) -> Vec<Item> {
        if self.body.ready().is_none() {
            return Vec::new();
        }
        let mut v = Vec::with_capacity(self.rows.len() + 2);
        for r in &self.rows {
            v.push(SettingItem::Row(r.key.path));
            if self.open != Some(r.key.path) {
                continue;
            }
            let n = lists::entries(r.key, self.raw(r.key.path).unwrap_or("")).len();
            v.extend((0..n).map(|i| SettingItem::Entry(r.key.path, i)));
            if matches!(r.key.widget, Widget::Strings { .. } | Widget::Rules) {
                v.push(SettingItem::Add(r.key.path));
            }
        }
        v.push(SettingItem::ResetPage);
        v.push(SettingItem::ShowToml);
        v.into_iter().map(Item::Setting).collect()
    }
}
