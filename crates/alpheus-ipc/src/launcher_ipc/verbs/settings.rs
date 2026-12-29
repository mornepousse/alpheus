//! `SettingsVerb`, the control center's settings verbs.

use alpheus_common::settings::keys::page::Page;

/// The control center's settings verbs (`settings ...`): the daemon's saved configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsVerb {
    /// `settings`: every settable key with its value and where it comes from.
    List,
    /// `settings check <key> <len>\n<toml>`: would this value pass, and would it restart the bar?
    Check { key: String, value: String },
    /// `settings set <key> <len>\n<toml>`: validate, save and apply.
    Set { key: String, value: String },
    /// `settings reset <key>`: forget the saved value.
    Reset(String),
    /// `settings reset-page <page>`: forget the saved values of a page.
    ResetPage(Page),
    /// `settings check-reset <key>`: would that reset restart the bar? Nothing changes.
    CheckReset(String),
    /// `settings check-reset-page <page>`: the same for a page's reset.
    CheckResetPage(Page),
    /// `settings toml <page>`: the page's saved lines in the user file's words.
    Toml(Page),
    /// `settings apps`: the apps of the notification history, newest first.
    Apps,
}
