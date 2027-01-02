//! The Theme tab's state and logic: the theme list, the choices made on it and the write of them.
//! The choices are the light/dark mode, the module colours, the bar style and (under `ghost`) the opacity, with their preview.
//! They are written to `theme.toml`, or to the daemon's settings when `theme.toml` cannot be written (`saved.rs`).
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

pub mod focus;
mod input;
mod open;
mod saved;
mod write;

pub(crate) use saved::focused_path;

use crate::app::center::tabs::appearance::focus::Focus;
use crate::look::entry::{Entry, WALLPAPER};
use crate::state::item::Item;
use alpheus_common::theme::mode::Mode;
use alpheus_common::theme::roles::Roles;
use alpheus_common::theme::settings::mode_setting::{ModeSetting, effective_mode};
use alpheus_common::theme::settings::module_colors::ModuleColors;
use alpheus_common::theme::settings::resolved::resolve;
use alpheus_common::theme::settings::source::ThemeSource;
use alpheus_common::theme::settings::style::BarStyle;
use alpheus_common::theme::settings::theme_settings::ThemeSettings;
use alpheus_common::theme::settings::{OPACITY_DEFAULT, Overrides};
use std::path::PathBuf;

/// The bar styles, in display order. theme.toml's value for a style is
/// `BarStyle::name()`: no second table to keep in step.
pub const STYLES: [BarStyle; 26] = BarStyle::ALL;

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

/// What one Enter writes to theme.toml: a value per setting that has the focus or differs from the
/// one in effect.
struct Dirty {
    theme: Option<&'static str>,
    mode: Option<&'static str>,
    colors: Option<&'static str>,
    style: Option<&'static str>,
}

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

/// How a bar style reads on its chip: its name in title case, the hyphen a space.
pub fn style_label(s: BarStyle) -> &'static str {
    match s {
        BarStyle::Calm => "Calm",
        BarStyle::Flat => "Flat",
        BarStyle::Underline => "Underline",
        BarStyle::Powerline => "Powerline",
        BarStyle::PowerlineRound => "Powerline round",
        BarStyle::Scrim => "Scrim",
        BarStyle::Veil => "Veil",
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

#[cfg(test)]
pub(crate) mod tests;
