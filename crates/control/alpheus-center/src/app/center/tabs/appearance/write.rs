//! What the Appearance tab writes to theme.toml on Enter, and what `Dirty` says about it.

use crate::app::center::App;
use crate::app::center::tabs::appearance::focus::Focus;
use crate::app::center::tabs::appearance::{AppearanceTab, Dirty, mode_label};
use crate::look::entry::Entry;
use crate::look::theme::Theme;
use crate::look::theme_file::{falls_back, write_settings};
use crate::look::writable::{Where, writable};
use alpheus_common::theme::mode_file::read_mode;
use alpheus_common::theme::saved::ThemeSaved;
use alpheus_common::theme::settings::mode_setting::ModeSetting;
use std::fmt::Write as _;
use std::time::Instant;

impl App {
    /// Writes theme.toml: the theme when the list has the focus (or the cursor moved off the one in
    /// effect), the mode when the mode row has it (or the chosen mode differs from the one in
    /// effect), the module colours likewise, the style likewise. Then the TUI reloads its own theme;
    /// the daemon reloads from the file. A failed write changes nothing but the status line. When
    /// theme.toml cannot be written the choice goes to the daemon's settings instead (`saved.rs`).
    pub(crate) fn appearance_apply(&mut self, now: Instant) {
        let a = &self.appearance;
        let Some(entry) = a.cursor_entry().copied() else { return };
        let dirty = a.dirty(entry);
        let Some(dir) = a.dir.clone() else { return self.appearance_failed("no config directory".into(), now) };
        if writable(&dir) == Where::Saved {
            return self.appearance_save(&dirty, entry, now);
        }
        match write_settings(&dir, &dirty.keys()) {
            Ok(()) => self.appearance_written(&dirty, entry, now),
            Err(e) if falls_back(&e) => self.appearance_save(&dirty, entry, now),
            Err(e) => self.appearance_failed(e.to_string(), now),
        }
    }

    /// The status line and the toast of a failed change.
    pub(in crate::app) fn appearance_failed(&mut self, why: String, now: Instant) {
        let msg = format!("Appearance: {why}");
        self.status.error = Some(msg.clone());
        self.toast(msg, true, now);
    }

    /// theme.toml was written: what was chosen is in effect, the TUI's own theme is read again, and
    /// a saved value of a key just written goes, so it does not mask the choice.
    fn appearance_written(&mut self, dirty: &Dirty, entry: Entry, now: Instant) {
        self.appearance.commit(dirty);
        self.appearance_reload();
        for (_, path) in dirty.lines() {
            self.appearance_unsave(path);
        }
        self.status.error = None;
        let msg = dirty.message(entry, self.appearance.mode);
        self.status.last = Some(msg.clone());
        self.toast(msg, false, now);
    }

    /// The TUI's own theme again, from theme.toml and the saved keys.
    pub(in crate::app) fn appearance_reload(&mut self) {
        if let Some(dir) = self.appearance.dir.clone() {
            let saved = self.appearance.state.as_deref().map(ThemeSaved::read).unwrap_or_default();
            self.theme = Theme::load(&dir, self.appearance.runtime.as_deref(), &saved).0;
        }
    }
}

impl Dirty {
    /// The `(key, value)` lines to write, in theme.toml's order.
    fn keys(&self) -> Vec<(&'static str, &'static str)> {
        let mut lines = Vec::new();
        for (key, value) in [("theme", self.theme), ("mode", self.mode), ("module_colors", self.colors), ("style", self.style)] {
            if let Some(value) = value {
                lines.push((key, value));
            }
        }
        lines
    }

    /// Each line with the path of its key in the settings table.
    pub(super) fn lines(&self) -> Vec<((&'static str, &'static str), &'static str)> {
        self.keys()
            .into_iter()
            .map(|l| {
                let path = match l.0 {
                    "theme" => "theme.theme",
                    "mode" => "theme.mode",
                    "module_colors" => "theme.module_colors",
                    _ => "theme.style",
                };
                (l, path)
            })
            .collect()
    }

    /// The toast and status line after a successful write of `entry`.
    pub(super) fn message(&self, entry: Entry, mode: ModeSetting) -> String {
        let mut msg = format!("Theme: {}, {}", entry.label, mode_label(mode).to_lowercase());
        if let Some(c) = self.colors {
            let _ = write!(msg, ", module colours {c}");
        }
        if let Some(s) = self.style {
            let _ = write!(msg, ", style {s}");
        }
        msg
    }
}

impl AppearanceTab {
    /// Which settings Enter would write, `entry` being the row under the cursor.
    fn dirty(&self, entry: Entry) -> Dirty {
        let mut dirty = Dirty { theme: None, mode: None, colors: None, style: None };
        if self.focus == Focus::List || self.applied != Some(self.cursor) {
            dirty.theme = Some(entry.key);
        }
        if self.focus == Focus::Mode || self.mode != self.applied_mode {
            dirty.mode = Some(self.mode.name());
        }
        if self.focus == Focus::Colors || self.module_colors != self.applied_module_colors {
            dirty.colors = Some(self.module_colors.name());
        }
        if self.focus == Focus::Style || self.style != self.applied_style {
            dirty.style = Some(self.style.name());
        }
        dirty
    }

    /// The write succeeded: what was chosen is now what is in effect.
    fn commit(&mut self, dirty: &Dirty) {
        if dirty.theme.is_some() {
            self.applied = Some(self.cursor);
        }
        self.applied_mode = self.mode;
        self.applied_module_colors = self.module_colors;
        self.applied_style = self.style;
        self.auto_mode = read_mode(self.runtime.as_deref());
        self.refresh_preview();
    }
}
