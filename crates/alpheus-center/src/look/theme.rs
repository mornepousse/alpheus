//! The control center's theme: the shared resolver's answer as ratatui colours.
//! The resolver is `alpheus_common::theme::settings`; the file also holds the shape the bar's `style` gives the controls.
//!
//! The control center is short-lived, so it resolves at start (theme.toml, the mode, the colour
//! files) and again only when the Theme tab writes theme.toml (`app/center/tabs/appearance/` reloads it). In mode `auto` the mode is the one the daemon publishes in
//! `$XDG_RUNTIME_DIR/alpheus/mode`; a missing file means dark. The file outlives the daemon, so
//! a control center started after the daemon stopped reads the last published mode: accepted, no
//! cleanup. The rest of the control center only ever sees `Theme`.
//!
//! Never:
//! - use D-Bus, to learn the mode or for anything else (the TUI never uses D-Bus);
//! - write a file: the Theme tab's one write is in `theme_file.rs`.
//!
//! See: docs/features/themes.md, docs/features/control-center.md (Theme).

use alpheus_common::theme::contrast::ratio;
use alpheus_common::theme::mode_file::read_mode;
use alpheus_common::theme::rgb::Rgb;
use alpheus_common::theme::roles::Roles;
use alpheus_common::theme::saved::ThemeSaved;
use alpheus_common::theme::settings::resolved::resolve_dir;
use ratatui::style::{Color, Modifier, Style};
use std::path::Path;

use super::shape::Shape;

/// The roles the control center draws with; each field says which theme role it is taken from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    /// `bar_bg`: the screen's background.
    pub bg: Color,
    pub fg: Color,
    /// `fg_dim`.
    pub muted: Color,
    /// `popup_bg`: status line, overlays, dialogs.
    pub surface: Color,
    pub accent: Color,
    /// A selected tab or row.
    pub selection: Color,
    /// Text on `accent_container`.
    pub on_accent: Color,
    /// A filled control: an active choice, a focused button.
    pub accent_container: Color,
    pub error: Color,
    pub ok: Color,
    pub warn: Color,
    /// `raised`: a card or a tile at rest.
    pub raised: Color,
    /// `pill_bg`: a card's body.
    pub pill: Color,
    pub accent2: Color,
    pub red: Color,
    pub orange: Color,
    pub yellow: Color,
    pub green: Color,
    pub cyan: Color,
    pub blue: Color,
    pub purple: Color,
    /// theme.toml's `style` also shapes the TUI.
    pub shape: Shape,
}

/// A shared-resolver colour as a ratatui one.
pub(crate) fn color(Rgb(r, g, b): Rgb) -> Color {
    Color::Rgb(r, g, b)
}

impl From<Roles> for Theme {
    fn from(r: Roles) -> Self {
        Theme {
            bg: color(r.bar_bg),
            fg: color(r.fg),
            muted: color(r.fg_dim),
            surface: color(r.popup_bg),
            accent: color(r.accent),
            selection: color(r.selection),
            on_accent: color(r.on_accent),
            accent_container: color(r.accent_container),
            error: color(r.error),
            ok: color(r.ok),
            warn: color(r.warn),
            raised: color(r.raised),
            pill: color(r.pill_bg),
            accent2: color(r.accent2),
            red: color(r.hues.red),
            orange: color(r.hues.orange),
            yellow: color(r.hues.yellow),
            green: color(r.hues.green),
            cyan: color(r.hues.cyan),
            blue: color(r.hues.blue),
            purple: color(r.hues.purple),
            shape: Shape::Flat,
        }
    }
}

impl Default for Theme {
    fn default() -> Self {
        Roles::default().into()
    }
}

impl Theme {
    /// `dir`'s theme.toml, with the settings file's saved theme keys over it, through the shared resolver (so colors.toml alone means the wallpaper),
    /// the mode (in mode auto, the daemon's mode file under `runtime`; None or no file: dark), then
    /// the colour files. Warnings: one line each, for the status line; only errors, never the
    /// informational notes (a missing light file, a preset without a light variant), which the
    /// daemon logs once.
    pub fn load(dir: &Path, runtime: Option<&Path>, saved: &ThemeSaved) -> (Theme, Vec<String>) {
        let (settings, resolved) = resolve_dir(dir, saved, || Some(read_mode(runtime)));
        let theme = Theme { shape: Shape::of(settings.style), ..resolved.roles.into() };
        (theme, resolved.warnings)
    }

    /// A selected tab, row or choice: normal text on `selection`.
    pub fn selected(&self) -> Style {
        Style::default().fg(self.fg).bg(self.selection).add_modifier(Modifier::BOLD)
    }

    /// `c` when it reads at `need`:1 over `over`, else `fg`: a hue (or `fg_dim`) as the ink of a glyph or
    /// a word on a fill the presets' data does not promise it on (the data fixes only `fg` on `raised`
    /// and `pill`, a few hues on `pill` and the hues on `bar_bg`). A colour that is not RGB passes.
    pub fn ink(&self, c: Color, over: Color, need: f32) -> Color {
        self.ink_or(c, over, need, self.fg)
    }

    /// `ink` with another fallback, for a fill `fg` does not read on (`on_accent` on a filled control).
    pub fn ink_or(&self, c: Color, over: Color, need: f32, alt: Color) -> Color {
        match (c, over) {
            (Color::Rgb(r, g, b), Color::Rgb(r2, g2, b2)) if ratio(Rgb(r, g, b), Rgb(r2, g2, b2)) < need => alt,
            _ => c,
        }
    }

    /// A filled control (an active choice, a focused button): `on_accent` on `accent_container`.
    pub fn filled(&self) -> Style {
        Style::default().fg(self.on_accent).bg(self.accent_container).add_modifier(Modifier::BOLD)
    }
}
