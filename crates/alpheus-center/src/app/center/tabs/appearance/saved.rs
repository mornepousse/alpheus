//! What the Appearance tab does with the daemon's settings, when `theme.toml` cannot take a choice.
//! A choice goes there when `theme.toml` cannot be written, the opacity always does, a saved value is reset when `theme.toml` takes the
//! choice, and the rows show where each value comes from. The verbs are the Settings tab's own
//! (`SettingsOp`); the checks and the file are the daemon's.
//!
//! Never:
//! - write the settings file: a choice is a `set`, a reset is a `reset`;
//! - commit a choice before the daemon has answered it: the state is read again from the files the
//!   answer left, so a refusal changes nothing;
//! - ask the daemon to reset a key it has not saved.
//!
//! See: docs/features/themes.md, docs/features/control-center.md (Appearance).

use super::Dirty;
use crate::app::center::App;
use crate::app::center::tabs::appearance::focus::Focus;
use crate::app::center::tabs::settings::TomlView;
use crate::app::center::tabs::settings::settings_op::SettingsOp;
use crate::app::center::tabs::settings::{RowView, row_view, step};
use crate::look::entry::Entry;
use crate::run::worker::op::Op;
use crate::state::loadable::Loadable;
use crate::state::overlay::Overlay;
use alpheus_common::settings::keys::page::Page;
use alpheus_common::settings::keys::{self, Key};
use alpheus_common::theme::saved::ThemeSaved;
use alpheus_common::theme::settings::load_settings_over;
use alpheus_common::theme::settings::style::BarStyle;
use alpheus_common::wire::settings::origin::Origin;
use alpheus_common::wire::settings::quote;
use std::time::Instant;

/// The settings key of the row `focus` is on; none for the `Show as TOML` line.
fn key_of(focus: Focus) -> Option<&'static Key> {
    keys::key(focused_path(focus)?)
}

/// The path of the settings key of the row `focus` is on.
pub(crate) fn focused_path(focus: Focus) -> Option<&'static str> {
    Some(match focus {
        Focus::List => "theme.theme",
        Focus::Mode => "theme.mode",
        Focus::Colors => "theme.module_colors",
        Focus::Style => "theme.style",
        Focus::Opacity => "theme.opacity",
        Focus::Toml => return None,
    })
}

impl App {
    /// The daemon's row of `path` as the screen shows it (tag and hint); none before the reply or
    /// without the daemon.
    pub fn appearance_view(&self, path: &str) -> Option<RowView> {
        let key = keys::key(path)?;
        self.settings.row(path).map(|row| row_view(key, row))
    }

    /// Whether the daemon holds a value of the theme page (saved or no longer passing).
    pub fn appearance_saved(&self) -> bool {
        self.settings
            .body
            .ready()
            .is_some_and(|b| b.rows.iter().any(|r| r.key.page == Page::Appearance && matches!(r.origin, Origin::Saved | Origin::Stale)))
    }

    /// Whether the daemon holds a value for the row under the focus (`r` Reset is offered then).
    pub fn appearance_focus_saved(&self) -> bool {
        key_of(self.appearance.focus).is_some_and(|k| self.row_saved(k.path))
    }

    fn row_saved(&self, path: &str) -> bool {
        self.settings.row(path).is_some_and(|r| matches!(r.origin, Origin::Saved | Origin::Stale))
    }

    /// Whether the opacity row is drawn: only the `ghost` style reads it.
    pub fn appearance_shows_opacity(&self) -> bool {
        self.appearance.style == BarStyle::Ghost
    }

    /// Moves the focus one row down or up, past a row that is not shown.
    pub(super) fn appearance_focus(&mut self, down: bool) {
        let mut at = self.appearance.focus;
        loop {
            let next = if down { at.next() } else { at.prev() };
            if next == at {
                return;
            }
            at = next;
            let shown = match at {
                Focus::Opacity => self.appearance_shows_opacity(),
                Focus::Toml => self.appearance_saved(),
                _ => true,
            };
            if shown {
                self.appearance.focus = at;
                return;
            }
        }
    }

    /// The chosen lines go to the daemon's settings, one `set` per key, because theme.toml cannot
    /// be written. Without the daemon nothing is sent and nothing changes.
    pub(super) fn appearance_save(&mut self, dirty: &Dirty, entry: Entry, now: Instant) {
        if let Loadable::Failed(why) = &self.settings.body {
            return self.appearance_failed(format!("theme.toml is read-only; {why}"), now);
        }
        for ((_, value), path) in dirty.lines() {
            if let Some(key) = keys::key(path) {
                self.send_op(Op::Settings(SettingsOp::Set { key: key.path, value: quote(value) }));
            }
        }
        self.status.error = None;
        let msg = format!("Saved in alpheus's settings: theme.toml is read-only ({})", dirty.message(entry, self.appearance.mode));
        self.status.last = Some(msg.clone());
        self.toast(msg, false, now);
    }

    /// theme.toml took the key: a value the daemon holds for it goes, so it does not mask the file.
    pub(super) fn appearance_unsave(&mut self, path: &'static str) {
        if self.row_saved(path)
            && let Some(key) = keys::key(path)
        {
            self.send_op(Op::Settings(SettingsOp::Reset(key.path)));
        }
    }

    /// ←/→ on the opacity: one step of the slider, from the value the row shows (so a key held down
    /// sends consecutive values), always to the daemon.
    pub(super) fn appearance_step_opacity(&mut self, dir: i8) {
        let Some(key) = keys::key("theme.opacity") else { return };
        let shown = format!("{:.2}", self.appearance.opacity);
        let Some(next) = step(key, &shown, dir) else { return };
        if let Ok(v) = next.parse::<f32>() {
            self.appearance.opacity = v;
        }
        self.send_op(Op::Settings(SettingsOp::Set { key: key.path, value: next }));
    }

    /// `r`: the daemon's saved value of the row under the focus goes; nothing is sent for a row
    /// that has none.
    pub(super) fn appearance_reset(&mut self) {
        if let Some(key) = key_of(self.appearance.focus) {
            self.appearance_unsave(key.path);
        }
    }

    /// `Show as TOML`: the overlay opens at once, theme.toml's words fill it.
    pub(super) fn appearance_show_toml(&mut self) {
        if self.appearance_saved() {
            self.overlay = Overlay::SettingToml(TomlView::default());
            self.send_op(Op::Settings(SettingsOp::Toml(Page::Appearance)));
        }
    }

    /// What the daemon answered to a theme key's set or reset: the state is read again from the
    /// files (a refusal changes nothing), the tab's rows are read again.
    pub(crate) fn appearance_done(&mut self, r: Result<(), String>, now: Instant) {
        if let Err(e) = r {
            self.appearance_failed(e, now);
        }
        self.appearance_sync();
        self.refresh_tab(now);
    }

    /// What is in effect, read again from theme.toml and the saved keys: the `●`, the chips'
    /// applied marks and the opacity follow, what the person chose and the cursor stay.
    fn appearance_sync(&mut self) {
        self.appearance_reload();
        let a = &mut self.appearance;
        let saved = a.state.as_deref().map(ThemeSaved::read).unwrap_or_default();
        let Some(dir) = a.dir.clone() else { return };
        let (settings, _) = load_settings_over(&dir, &saved);
        let key = match &settings.source {
            alpheus_common::theme::settings::source::ThemeSource::Wallpaper => crate::look::entry::WALLPAPER,
            alpheus_common::theme::settings::source::ThemeSource::Preset(name) => name,
        };
        a.applied = a.entries.iter().position(|e| e.key == key);
        a.applied_mode = settings.mode;
        a.applied_module_colors = settings.module_colors;
        a.applied_style = settings.style;
        a.opacity = settings.opacity;
    }
}
