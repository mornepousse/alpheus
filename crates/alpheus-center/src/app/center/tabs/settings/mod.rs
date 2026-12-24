//! The Settings tab: four pages of the daemon's saved settings, drawn from the table of keys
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

mod edit;
mod land;
mod lists;
mod night;
mod pages;
mod picker;
mod rows;
mod rules;

pub use edit::{Target as EditTarget, TextEdit, TomlView};
pub use lists::{Entry, moved, words_value};
pub use picker::AppPicker;
pub use rows::{RowView, chooser_next, row_view, step};
pub use rules::{HINT as RULES_HINT, KEY as RULES_KEY, MAX as RULES_MAX, count as rule_count};

use crate::app::center::App;
use crate::backends::result::BResult;
use crate::backends::{SettingsControl, Verdict, daemon::NOT_RUNNING};
use crate::run::worker::op::Op;
use crate::run::worker::update::Update;
use crate::state::item::Item;
use crate::state::loadable::Loadable;
use crate::state::overlay::Overlay;
use crate::state::overlay::asked::Asked;
use crate::state::overlay::confirm::Confirm;
use alpheus_common::settings::keys::Key;
use alpheus_common::settings::keys::class::Class;
use alpheus_common::settings::keys::page::Page;
use alpheus_common::settings::keys::widget::Widget;
use alpheus_common::wire::settings::SettingsBody;
use alpheus_common::wire::settings::origin::Origin;
use alpheus_common::wire::settings::row::Row;
use std::time::{Duration, Instant};

/// How long after a confirmed restart the tab reads the daemon again.
const REREAD_AFTER: Duration = Duration::from_secs(2);

/// A change, a reset or a question for the daemon. The key is the table's own (`&'static`), so a
/// request can only name a key the table lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsOp {
    Set {
        key: &'static str,
        value: String,
    },
    /// Would this value pass, and would it restart the daemon? Nothing changes.
    Check {
        key: &'static str,
        value: String,
    },
    Reset(&'static str),
    ResetPage(Page),
    /// Would this reset restart the daemon? Nothing changes.
    CheckReset(&'static str),
    CheckResetPage(Page),
    /// The page's saved lines, in the user file's words.
    Toml(Page),
    /// The apps of the notification history, newest first.
    Apps,
}

impl SettingsOp {
    /// Whether the daemon's answer is more than done.
    pub fn answers(&self) -> bool {
        matches!(
            self,
            SettingsOp::Check { .. } | SettingsOp::CheckReset(_) | SettingsOp::CheckResetPage(_) | SettingsOp::Toml(_) | SettingsOp::Apps
        )
    }
}

/// What a question brings back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsAnswer {
    Done,
    Verdict(Verdict),
    Text(String),
    Apps(Vec<String>),
}

/// Asks the daemon (the worker's side).
pub fn ask(c: &dyn SettingsControl, op: &SettingsOp) -> BResult<SettingsAnswer> {
    Ok(match op {
        SettingsOp::Set { key, value } => c.set(key, value).map(|()| SettingsAnswer::Done)?,
        SettingsOp::Check { key, value } => SettingsAnswer::Verdict(c.check(key, value)?),
        SettingsOp::Reset(key) => c.reset(key).map(|()| SettingsAnswer::Done)?,
        SettingsOp::ResetPage(page) => c.reset_page(*page).map(|()| SettingsAnswer::Done)?,
        SettingsOp::CheckReset(key) => SettingsAnswer::Verdict(c.check_reset(key)?),
        SettingsOp::CheckResetPage(page) => SettingsAnswer::Verdict(c.check_reset_page(*page)?),
        SettingsOp::Toml(page) => SettingsAnswer::Text(c.toml(*page)?),
        SettingsOp::Apps => SettingsAnswer::Apps(c.apps()?),
    })
}

/// What a reset that restarts the daemon resets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResetTarget {
    Key(&'static str),
    Page(Page),
}

/// A focusable row of the tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingItem {
    /// A key's own row, by its path.
    Row(&'static str),
    /// One entry of a list row (a word of a fixed list, a string of a free one), by position.
    Entry(&'static str, usize),
    /// `Add…` under a free list.
    Add(&'static str),
    ResetPage,
    ShowToml,
}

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

impl App {
    /// Opens on `page` of the Settings tab (`--page`).
    pub fn open_settings_page(&mut self, page: Page) {
        self.settings.set_page(page);
    }

    /// What the worker brought for this tab: the rows, the answer of a question, the end of a change.
    pub(in crate::app) fn settings_update(&mut self, u: Update, now: Instant) {
        match u {
            Update::Settings(r) => self.settings.load(r),
            Update::SettingsAnswer(op, r) => self.settings_answer(op, r, now),
            Update::Done(op, r) => {
                self.op_answered(&op);
                self.settings_done(op, r, now);
            }
            _ => {}
        }
    }

    /// Sends a change of `key` to `value`: asked first when it may restart the daemon, else set at
    /// once, and shown as saved without waiting.
    pub(in crate::app) fn settings_send(&mut self, key: &'static Key, value: String) {
        if key.class == Class::MayRestart {
            self.send_op(Op::Settings(SettingsOp::Check { key: key.path, value }));
        } else {
            self.settings.show(key.path, &value);
            self.send_op(Op::Settings(SettingsOp::Set { key: key.path, value }));
        }
    }

    /// The key the focused item belongs to.
    fn focused_key(&self) -> Option<&'static Key> {
        match self.focused()? {
            Item::Setting(SettingItem::Row(p) | SettingItem::Entry(p, _) | SettingItem::Add(p)) => alpheus_common::settings::keys::key(p),
            _ => None,
        }
    }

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

    /// Whether the focused row has a value saved here (the hint offers `r Reset` only then).
    pub fn settings_focus_saved(&self) -> bool {
        self.tab == crate::state::tab::Tab::Settings
            && self
                .focused_key()
                .is_some_and(|k| self.settings.row(k.path).is_some_and(|r| matches!(r.origin, Origin::Saved | Origin::Stale)))
    }

    /// `r` on a row: its saved value goes. Nothing is sent for a row with none.
    pub(in crate::app) fn settings_reset(&mut self) {
        let Some(key) = self.focused_key() else { return };
        if self.settings.row(key.path).is_some_and(|r| matches!(r.origin, Origin::Saved | Origin::Stale)) {
            // Only a key that may restart the daemon is asked about first.
            let op = if key.class == Class::MayRestart { SettingsOp::CheckReset(key.path) } else { SettingsOp::Reset(key.path) };
            self.send_op(Op::Settings(op));
        }
    }

    /// Show as TOML: the overlay opens at once, the daemon's lines fill it.
    fn settings_show_toml(&mut self) {
        if !self.settings.saved_on_page() {
            return;
        }
        let page = self.settings.page;
        self.overlay = Overlay::SettingToml(TomlView::default());
        self.send_op(Op::Settings(SettingsOp::Toml(page)));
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

    /// An answer of the daemon to a change: the text box closes or keeps its refusal; the tab is
    /// read again, unless the daemon is about to restart.
    pub(in crate::app) fn settings_done(&mut self, op: Op, r: BResult<()>, now: Instant) {
        let Op::Settings(sop) = &op else { return };
        let boxed = edit::answered(self, sop, r.as_ref().err().map(ToString::to_string));
        match r {
            Ok(()) if self.settings.restarting => {
                self.settings.load(Err(NOT_RUNNING.to_string()));
                self.settings.restarting = true;
                self.settings.reread_at = Some(now + REREAD_AFTER);
            }
            Ok(()) => self.refresh_tab(now),
            Err(e) => {
                // A box shows the words itself; anywhere else the toast does.
                if !boxed {
                    let msg = format!("Settings: {e}");
                    self.status.error = Some(msg.clone());
                    self.toast(msg, true, now);
                }
                self.refresh_tab(now); // cancels what was shown ahead of the answer
            }
        }
    }

    /// A question's answer: a verdict (go on, or ask first), the page's TOML, the history's apps.
    pub(in crate::app) fn settings_answer(&mut self, op: SettingsOp, r: Result<SettingsAnswer, String>, now: Instant) {
        self.op_answered(&Op::Settings(op.clone()));
        match (op, r) {
            (SettingsOp::Check { key, value }, Ok(SettingsAnswer::Verdict(Verdict::Applies))) => {
                self.settings.show(key, &value);
                self.send_op(Op::Settings(SettingsOp::Set { key, value }));
            }
            (SettingsOp::Check { key, value }, Ok(SettingsAnswer::Verdict(Verdict::Restarts(reason)))) => {
                self.overlay = Overlay::Confirm(Confirm { action: Asked::Setting { key, value, reason }, yes_focused: false });
            }
            (SettingsOp::CheckReset(key), Ok(SettingsAnswer::Verdict(v))) => self.reset_verdict(ResetTarget::Key(key), v),
            (SettingsOp::CheckResetPage(page), Ok(SettingsAnswer::Verdict(v))) => self.reset_verdict(ResetTarget::Page(page), v),
            (SettingsOp::Toml(_), Ok(SettingsAnswer::Text(text))) => edit::toml_arrived(self, text, now),
            (SettingsOp::Apps, Ok(SettingsAnswer::Apps(apps))) => picker::arrived(self, apps),
            (SettingsOp::Check { .. } | SettingsOp::CheckReset(_) | SettingsOp::CheckResetPage(_), Err(e)) => {
                if !edit::refuse(self, &e) {
                    let msg = format!("Settings: {e}");
                    self.status.error = Some(msg.clone());
                    self.toast(msg, true, now);
                }
            }
            (_, Err(e)) => {
                self.overlay = Overlay::None;
                let msg = format!("Settings: {e}");
                self.status.error = Some(msg.clone());
                self.toast(msg, true, now);
            }
            _ => {}
        }
    }

    /// What Yes on the box of a restart or of a page reset sends.
    pub(in crate::app) fn settings_confirmed(&mut self, ask: Asked) {
        match ask {
            Asked::Setting { key, value, .. } => {
                self.settings.restarting = true;
                self.send_op(Op::Settings(SettingsOp::Set { key, value }));
            }
            Asked::ResetPage(page) => self.send_op(Op::Settings(SettingsOp::ResetPage(page))),
            Asked::Reset { target, .. } => {
                self.settings.restarting = true;
                self.send_op(Op::Settings(match target {
                    ResetTarget::Key(key) => SettingsOp::Reset(key),
                    ResetTarget::Page(page) => SettingsOp::ResetPage(page),
                }));
            }
            _ => {}
        }
    }

    /// The daemon's verdict on a reset: a key's goes on, a page's is asked (as always), and a
    /// restart is asked in its own words, whichever it is.
    fn reset_verdict(&mut self, target: ResetTarget, v: Verdict) {
        let action = match (v, target) {
            (Verdict::Restarts(reason), target) => Asked::Reset { target, reason },
            (Verdict::Applies, ResetTarget::Page(page)) => Asked::ResetPage(page),
            (Verdict::Applies, ResetTarget::Key(key)) => return self.send_op(Op::Settings(SettingsOp::Reset(key))),
        };
        self.overlay = Overlay::Confirm(Confirm { action, yes_focused: false });
    }

    /// The clock tick: reads the tab once after a confirmed restart, when the daemon is back.
    pub(in crate::app) fn settings_tick(&mut self, now: Instant) {
        if self.settings.reread_at.is_some_and(|t| now >= t) {
            self.settings.reread_at = None;
            self.refresh_tab(now);
        }
    }
}

#[cfg(test)]
pub(crate) mod testing;
#[cfg(test)]
mod tests;
