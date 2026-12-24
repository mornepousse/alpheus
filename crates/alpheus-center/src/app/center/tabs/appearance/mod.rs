//! The Theme tab's state and logic: the theme list, the light/dark mode, the module colours, the
//! bar style and (under `ghost`) the opacity, their preview, and the write of `theme.toml`, or of the
//! daemon's settings when `theme.toml` cannot be written (`saved.rs`).
//!
//! Nothing is computed until the tab is shown (`appearance_open`). Moving the cursor or a chip only
//! changes the preview; Enter (or a click on a chip, which applies at once) writes the settings with
//! `crate::look::theme_file::write_settings` and reloads the TUI's own theme. The daemon follows by its
//! own reload of the file (an inotify watch).
//!
//! A choice goes to `theme.toml` when it can be written (any saved value of the same key is then
//! reset, so the last choice wins), else to the daemon's settings file through the settings verbs;
//! the opacity always goes to the settings. The rows are tagged (`saved`, `theme.toml`, `not
//! applied`) from the daemon's `settings` reply, which this tab reads when shown.
//!
//! Never:
//! - write the settings file or read it other than as the theme reader does: the daemon is its only
//!   writer, the verbs its only door;
//! - touch D-Bus: the tab reads the mode the daemon publishes in `$XDG_RUNTIME_DIR` instead;
//! - write anything but `theme.toml`'s keys (`theme`, `mode`, `module_colors`, `style`): a setting
//!   the user left alone is not written, and a failed write changes nothing but the status line;
//! - draw anything: `views/appearance/mod.rs` draws the tab from this state.
//!
//! See: docs/features/themes.md, docs/features/control-center.md.

use crate::app::center::App;
use crate::look::entry::{Entry, WALLPAPER, entries};
use crate::look::theme::Theme;
use crate::look::theme_file::{falls_back, write_settings};
use crate::look::writable::{Where, writable};
use crate::state::intent::action::Action;
use crate::state::item::Item;
use alpheus_common::theme::mode_file::read_mode;
use alpheus_common::theme::saved::ThemeSaved;
use alpheus_common::theme::settings::{
    BarStyle, ModeSetting, ModuleColors, OPACITY_DEFAULT, Overrides, ThemeSettings, ThemeSource, effective_mode, load_settings_over,
    resolve,
};
use alpheus_common::theme::{Mode, Roles};
use std::path::PathBuf;
use std::time::Instant;

/// The Appearance tab has no focusable items: its cursor and its rows are its own (`Focus`).
pub(in crate::app) fn items() -> Vec<Item> {
    Vec::new()
}

/// How a mode setting reads on its chip.
pub fn mode_label(m: ModeSetting) -> &'static str {
    match m {
        ModeSetting::Auto => "Auto",
        ModeSetting::Dark => "Dark",
        ModeSetting::Light => "Light",
    }
}

/// How a module-colours setting reads on its chip.
pub fn colors_label(m: ModuleColors) -> &'static str {
    match m {
        ModuleColors::None => "None",
        ModuleColors::Icons => "Icons",
        ModuleColors::Full => "Full",
        ModuleColors::Pills => "Pills",
    }
}

/// The bar styles, in display order. theme.toml's value for a style is
/// `BarStyle::name()`: no second table to keep in step.
pub const STYLES: [BarStyle; 23] = BarStyle::ALL;

/// How a bar style reads on its chip: its name in title case, the hyphen a space.
pub fn style_label(s: BarStyle) -> &'static str {
    match s {
        BarStyle::Flat => "Flat",
        BarStyle::Underline => "Underline",
        BarStyle::Powerline => "Powerline",
        BarStyle::PowerlineRound => "Powerline round",
        BarStyle::Floating => "Floating",
        BarStyle::Ghost => "Ghost",
        BarStyle::Gradient => "Gradient",
        BarStyle::Stripe => "Stripe",
        BarStyle::Halo => "Halo",
        BarStyle::Fade => "Fade",
        BarStyle::Raised => "Raised",
        BarStyle::Capsules => "Capsules",
        BarStyle::Rails => "Rails",
        BarStyle::Wells => "Wells",
        BarStyle::Chips => "Chips",
        BarStyle::Dots => "Dots",
        BarStyle::Brackets => "Brackets",
        BarStyle::Dividers => "Dividers",
        BarStyle::Islands => "Islands",
        BarStyle::FloatIslands => "Float islands",
        BarStyle::Wings => "Wings",
        BarStyle::Tab => "Tab",
        BarStyle::Notch => "Notch",
    }
}

/// Where the keyboard focus is: the theme list or one of the setting rows below it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Focus {
    #[default]
    List,
    Mode,
    Colors,
    Style,
    /// The opacity slider, under `ghost` only.
    Opacity,
    /// The `Show as TOML` line, when a theme key is saved.
    Toml,
}

impl Focus {
    /// The row below, stopping on the last one (a row that is not shown is skipped by the caller).
    pub fn next(self) -> Focus {
        match self {
            Focus::List => Focus::Mode,
            Focus::Mode => Focus::Colors,
            Focus::Colors => Focus::Style,
            Focus::Style => Focus::Opacity,
            Focus::Opacity | Focus::Toml => Focus::Toml,
        }
    }

    /// The row above, stopping on the list.
    pub fn prev(self) -> Focus {
        match self {
            Focus::List | Focus::Mode => Focus::List,
            Focus::Colors => Focus::Mode,
            Focus::Style => Focus::Colors,
            Focus::Opacity => Focus::Style,
            Focus::Toml => Focus::Opacity,
        }
    }
}

/// The tab's state: the theme list and its cursor, the settings chosen (previewed) and the ones in
/// effect (what `theme.toml` says), and the preview's roles. Empty until the tab is first shown.
pub struct AppearanceTab {
    /// The config directory (theme.toml, colors.toml); None: nothing can be written.
    pub dir: Option<PathBuf>,
    /// The state directory, where the settings file keeps the saved theme keys.
    pub state: Option<PathBuf>,
    /// $XDG_RUNTIME_DIR, where the daemon publishes its mode.
    pub runtime: Option<PathBuf>,
    /// Empty until the tab is first shown.
    pub entries: Vec<Entry>,
    /// The row under the cursor.
    pub cursor: usize,
    /// The theme in effect (the "●"), None when it is not in the list.
    pub applied: Option<usize>,
    /// The mode chosen (previewed; written by Enter).
    pub mode: ModeSetting,
    /// The mode in effect, as theme.toml says.
    pub applied_mode: ModeSetting,
    /// Where the keyboard focus is (exactly one place).
    pub focus: Focus,
    /// The module colours chosen (previewed; written by Enter).
    pub module_colors: ModuleColors,
    /// The module colours in effect, as theme.toml says.
    pub applied_module_colors: ModuleColors,
    /// The bar style chosen (previewed; written by Enter).
    pub style: BarStyle,
    /// The bar style in effect, as theme.toml says.
    pub applied_style: BarStyle,
    /// The opacity in effect (what `ghost` paints with).
    pub opacity: f32,
    /// The roles under the cursor, for the chosen mode.
    pub preview: Option<Roles>,
    /// The user's `[colors]` overrides: the preview shows what Enter will produce.
    overrides: Overrides,
    /// A note on the preview (the wallpaper's colour file missing or invalid).
    pub preview_note: Option<String>,
    /// The mode the daemon publishes, read when the tab opens and after each write.
    auto_mode: Mode,
    /// The wallpaper's roles for one mode, read once per mode.
    wallpaper: Option<(Mode, Roles, Option<String>)>,
}

impl Default for AppearanceTab {
    fn default() -> Self {
        AppearanceTab {
            dir: None,
            state: None,
            runtime: None,
            entries: Vec::new(),
            cursor: 0,
            applied: None,
            mode: ModeSetting::Auto,
            applied_mode: ModeSetting::Auto,
            focus: Focus::List,
            module_colors: ModuleColors::default(),
            applied_module_colors: ModuleColors::default(),
            style: BarStyle::default(),
            applied_style: BarStyle::default(),
            opacity: OPACITY_DEFAULT,
            preview: None,
            preview_note: None,
            overrides: Overrides::default(),
            auto_mode: Mode::Dark,
            wallpaper: None,
        }
    }
}

impl AppearanceTab {
    /// The mode the preview is drawn in.
    pub fn effective_mode(&self) -> Mode {
        effective_mode(self.mode, Some(self.auto_mode))
    }

    /// The theme under the cursor, if the list has been read.
    pub fn cursor_entry(&self) -> Option<&Entry> {
        self.entries.get(self.cursor)
    }

    /// Re-resolves the preview for the cursor and the chosen mode. Presets read nothing; the
    /// wallpaper's files are read once per mode.
    fn refresh_preview(&mut self) {
        let Some(entry) = self.entries.get(self.cursor).copied() else { return };
        let mode = self.effective_mode();
        let dir = self.dir.clone().unwrap_or_default();
        let settings = |source| ThemeSettings {
            source,
            mode: self.mode,
            overrides: self.overrides.clone(),
            module_colors: self.module_colors,
            ..ThemeSettings::default()
        };
        if entry.key == WALLPAPER {
            // The wallpaper's colour files are read again only when the mode they are read for changes.
            let up_to_date = match &self.wallpaper {
                Some((m, ..)) => *m == mode,
                None => false,
            };
            if !up_to_date {
                let (roles, warnings) = resolve(&settings(ThemeSource::Wallpaper), mode, &dir);
                self.wallpaper = Some((mode, roles, warnings.into_iter().next()));
            }
            if let Some((_, roles, note)) = &self.wallpaper {
                self.preview = Some(*roles);
                self.preview_note = note.clone();
            }
        } else {
            let (roles, _) = resolve(&settings(ThemeSource::Preset(entry.key)), mode, &dir);
            self.preview = Some(roles);
            self.preview_note = None;
        }
    }
}

impl App {
    /// The tab is being shown: reads theme.toml (what is in effect), the daemon's mode and the
    /// preview. Everything the tab computes starts here.
    pub(crate) fn appearance_open(&mut self) {
        let a = &mut self.appearance;
        a.entries = entries();
        let saved = a.state.as_deref().map(ThemeSaved::read).unwrap_or_default();
        let (settings, _) = match &a.dir {
            Some(dir) => load_settings_over(dir, &saved),
            None => (ThemeSettings::default(), Vec::new()),
        };
        let key = match &settings.source {
            ThemeSource::Wallpaper => WALLPAPER,
            ThemeSource::Preset(name) => name,
        };
        a.overrides = settings.overrides.clone();
        a.applied = a.entries.iter().position(|e| e.key == key);
        a.cursor = a.applied.unwrap_or(0);
        a.mode = settings.mode;
        a.applied_mode = settings.mode;
        a.focus = Focus::List;
        a.module_colors = settings.module_colors;
        a.applied_module_colors = settings.module_colors;
        a.style = settings.style;
        a.applied_style = settings.style;
        a.opacity = settings.opacity;
        a.auto_mode = read_mode(a.runtime.as_deref());
        a.wallpaper = None;
        a.refresh_preview();
    }

    /// A key of the Appearance tab. false: not ours, the generic handling goes on (Esc, 1–7, help…).
    pub(crate) fn appearance_action(&mut self, a: Action, now: Instant) -> bool {
        let last = self.appearance.entries.len().saturating_sub(1);
        let ap = &mut self.appearance;
        // Up and Down walk the list then the rows, Down past the last theme reaching them; Tab
        // changes tab, as everywhere.
        let focus = ap.focus;
        match a {
            // Walking past the list chose no theme: the cursor goes back to the one in effect, so
            // the preview shows it and Enter on a row applies that row only.
            Action::Down if focus == Focus::List && ap.cursor == last => {
                ap.focus = Focus::Mode;
                ap.cursor = ap.applied.unwrap_or(ap.cursor);
                ap.refresh_preview();
            }
            Action::Up if focus != Focus::List => self.appearance_focus(false),
            Action::Down if focus != Focus::List => self.appearance_focus(true),
            Action::PageUp | Action::PageDown | Action::Home | Action::End if focus != Focus::List => {}
            Action::Up => self.appearance_move(-1),
            Action::Down => self.appearance_move(1),
            Action::PageUp => self.appearance_move(-5),
            Action::PageDown => self.appearance_move(5),
            Action::Home => self.appearance_move(-(last as i32)),
            Action::End => self.appearance_move(last as i32),
            Action::Left | Action::Decrease if focus == Focus::Mode => self.appearance_step(-1),
            Action::Right | Action::Increase if focus == Focus::Mode => self.appearance_step(1),
            Action::Left | Action::Decrease if focus == Focus::Colors => self.appearance_step_colors(-1),
            Action::Right | Action::Increase if focus == Focus::Colors => self.appearance_step_colors(1),
            Action::Left | Action::Decrease if focus == Focus::Style => self.appearance_step_style(-1),
            Action::Right | Action::Increase if focus == Focus::Style => self.appearance_step_style(1),
            Action::Left | Action::Decrease if focus == Focus::Opacity => self.appearance_step_opacity(-1),
            Action::Right | Action::Increase if focus == Focus::Opacity => self.appearance_step_opacity(1),
            Action::Left | Action::Right | Action::Decrease | Action::Increase => {}
            Action::Activate if focus == Focus::Toml => self.appearance_show_toml(),
            Action::Activate => self.appearance_apply(now),
            Action::UnitRestart => self.appearance_reset(),
            _ => return false,
        }
        true
    }

    /// Moves the cursor: the preview only, nothing is written.
    fn appearance_move(&mut self, delta: i32) {
        let a = &mut self.appearance;
        a.cursor = (a.cursor as i32 + delta).clamp(0, a.entries.len().saturating_sub(1) as i32) as usize;
        a.refresh_preview();
    }

    fn appearance_step(&mut self, delta: i32) {
        let a = &mut self.appearance;
        let i = ModeSetting::ALL.iter().position(|m| *m == a.mode).unwrap_or(0) as i32;
        a.mode = ModeSetting::ALL[(i + delta).clamp(0, ModeSetting::ALL.len() as i32 - 1) as usize];
        a.refresh_preview();
    }

    fn appearance_step_colors(&mut self, delta: i32) {
        let a = &mut self.appearance;
        let i = ModuleColors::ALL.iter().position(|m| *m == a.module_colors).unwrap_or(0) as i32;
        a.module_colors = ModuleColors::ALL[(i + delta).clamp(0, ModuleColors::ALL.len() as i32 - 1) as usize];
        a.refresh_preview();
    }

    /// The preview's roles do not depend on the style: nothing to refresh, the next draw shows it.
    fn appearance_step_style(&mut self, delta: i32) {
        let a = &mut self.appearance;
        let i = STYLES.iter().position(|s| *s == a.style).unwrap_or(0) as i32;
        a.style = STYLES[(i + delta).clamp(0, STYLES.len() as i32 - 1) as usize];
    }

    /// A click on a theme: selects it; a click on the row already under the cursor applies it.
    pub(crate) fn appearance_click_theme(&mut self, i: usize, now: Instant) {
        let a = &mut self.appearance;
        a.focus = Focus::List;
        if i >= a.entries.len() {
            return;
        }
        if a.cursor == i {
            self.appearance_apply(now);
        } else {
            a.cursor = i;
            a.refresh_preview();
        }
    }

    /// A click on a mode applies it at once.
    pub(crate) fn appearance_click_mode(&mut self, m: ModeSetting, now: Instant) {
        let a = &mut self.appearance;
        a.focus = Focus::Mode;
        a.mode = m;
        a.refresh_preview();
        self.appearance_apply(now);
    }

    /// A click on a module-colours value applies it at once.
    pub(crate) fn appearance_click_colors(&mut self, m: ModuleColors, now: Instant) {
        let a = &mut self.appearance;
        a.focus = Focus::Colors;
        a.module_colors = m;
        a.refresh_preview();
        self.appearance_apply(now);
    }

    /// A click on a style applies it at once.
    pub(crate) fn appearance_click_style(&mut self, s: BarStyle, now: Instant) {
        let a = &mut self.appearance;
        a.focus = Focus::Style;
        a.style = s;
        self.appearance_apply(now);
    }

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

mod saved;

pub(crate) use saved::focused_path;

/// What one Enter writes to theme.toml: a value per setting that has the focus or differs from the
/// one in effect.
struct Dirty {
    theme: Option<&'static str>,
    mode: Option<&'static str>,
    colors: Option<&'static str>,
    style: Option<&'static str>,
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
    fn lines(&self) -> Vec<((&'static str, &'static str), &'static str)> {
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
    fn message(&self, entry: Entry, mode: ModeSetting) -> String {
        let mut msg = format!("Theme: {}, {}", entry.label, mode_label(mode).to_lowercase());
        if let Some(c) = self.colors {
            msg.push_str(&format!(", module colours {c}"));
        }
        if let Some(s) = self.style {
            msg.push_str(&format!(", style {s}"));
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

#[cfg(test)]
pub(crate) mod tests;
