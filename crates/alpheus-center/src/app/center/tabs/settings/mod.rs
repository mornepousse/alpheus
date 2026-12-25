//! The Settings tab's state: four pages of the daemon's saved settings.
//! They are drawn from the table of keys
//! (`alpheus_common::settings::keys`) and the daemon's one `settings` reply. A change goes to the
//! daemon (`SettingsOp`), which validates it with the checks of the files, saves it and applies it;
//! this side only sends what a row shows, one step at a time.
//!
//! The tab reads when it is shown and after each change, never on a period
//! (`TabSpec::refresh` is `None`). Without the daemon or with an older one it has no row and says
//! why. A class S change (it starts or stops a source) is `check`ed first and asked about: the
//! daemon restarts itself once it is saved.
//!
//! Never:
//! - write a settings file or read one: the daemon is its only writer;
//! - validate a value: the daemon's checks are the ones of `bar.toml`, with the same words;
//! - log or keep a value beyond the rows of the last reply.
//!
//! See: docs/features/settings.md, docs/features/control-center.md (Settings).

mod act;
mod edit;
mod land;
mod lists;
mod night;
mod pages;
mod picker;
pub mod reset_target;
mod rows;
mod rules;
pub mod setting_item;
pub mod settings_answer;
pub mod settings_op;
mod tab;

pub use edit::TextEdit;
pub use edit::target::Target as EditTarget;
pub use edit::toml_view::TomlView;
pub use lists::{Entry, moved, words_value};
pub use picker::AppPicker;
pub use rows::{RowView, chooser_next, row_view, step};
pub use rules::{HINT as RULES_HINT, KEY as RULES_KEY, MAX as RULES_MAX, count as rule_count};

use crate::state::loadable::Loadable;
use alpheus_common::settings::keys::page::Page;
use alpheus_common::wire::settings::SettingsBody;
use std::time::{Duration, Instant};

/// How long after a confirmed restart the tab reads the daemon again.
const REREAD_AFTER: Duration = Duration::from_secs(2);

/// What the tab remembers: the page, the daemon's last reply and the rows drawn from it.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsTab {
    pub page: Page,
    pub rows: Vec<RowView>,
    pub body: Loadable<SettingsBody>,
    /// A chooser the person has moved and not saved: the key and the word under the cursor.
    pub choice: Option<(&'static str, String)>,
    /// The apps of the notification history, newest first, as the daemon last said them.
    pub apps: Vec<String>,
    /// The list whose entries are shown under its row (Enter on the row opens and closes it).
    pub open: Option<&'static str>,
    /// A confirmed restart is on its way: the tab says the daemon is away until the next read.
    pub restarting: bool,
    /// When to read the tab again after a confirmed restart (once the daemon is back).
    pub reread_at: Option<Instant>,
}

impl Default for SettingsTab {
    fn default() -> Self {
        SettingsTab {
            page: Page::LISTED[0],
            rows: Vec::new(),
            body: Loadable::Loading,
            choice: None,
            apps: Vec::new(),
            open: None,
            restarting: false,
            reread_at: None,
        }
    }
}

/// The page the tab lists under `slug`; an unknown one (or Appearance, which has its own tab) is none.
pub fn listed_page(slug: &str) -> Option<Page> {
    Page::from_slug(slug).filter(|p| Page::LISTED.contains(p))
}

/// How many strings a one-line TOML array holds.
pub fn list_len(raw: &str) -> usize {
    rows::list_of(raw).len()
}

/// Whether the question a Reset of this page asks is about `page`: the noun of its sentence.
pub fn page_noun(page: Page) -> &'static str {
    match page {
        Page::Bar => "the bar's",
        Page::Launcher => "the launcher's",
        Page::Notifications => "the notifications'",
        Page::Automations => "the automations'",
        Page::Appearance => "the appearance's",
    }
}

#[cfg(test)]
pub(crate) mod testing;
#[cfg(test)]
mod tests;
