//! A tint resolved to its colour in the theme's roles.

use crate::grid::hue::Hue;
use crate::grid::tint::Tint;
use alpheus_common::theme::rgb::Rgb;
use alpheus_common::theme::roles::Roles;

/// A tint's colour on a surface whose own background is `base` (`Tint::Bg`). The painter picks the
/// base from its entry point: `paint` (bars) passes `bar_bg`, `paint_boxed` (popups, the launcher)
/// `popup_bg` — no caller can pass the wrong one.
pub fn color(r: &Roles, base: Rgb, t: Tint) -> Rgb {
    match t {
        Tint::Bg => base,
        Tint::Fg => r.fg,
        Tint::FgDim => r.fg_dim,
        Tint::OnAccent => r.on_accent,
        Tint::Accent => r.accent,
        Tint::AccentContainer => r.accent_container,
        Tint::Accent2 => r.accent2,
        Tint::Pill => r.pill_bg,
        Tint::Selection => r.selection,
        Tint::Warn => r.warn,
        Tint::Error => r.error,
        Tint::Urgent => r.urgent,
        Tint::Hue(h) => match h {
            Hue::Red => r.hues.red,
            Hue::Orange => r.hues.orange,
            Hue::Yellow => r.hues.yellow,
            Hue::Green => r.hues.green,
            Hue::Cyan => r.hues.cyan,
            Hue::Blue => r.hues.blue,
            Hue::Purple => r.hues.purple,
        },
    }
}
