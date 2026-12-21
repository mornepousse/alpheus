//! Painting a grid of cells, and a boxed surface, into a shared-memory buffer.
//!
//! The pieces both the bar and the lock draw with: a tint resolved to a role's colour, the cell
//! backgrounds and glyphs of a grid, a box's shapes, rows, lines and graphs and its frame. What
//! only the bar's styles need (blocks, decorations, the per-style passes) stays in the daemon.
//!
//! Never:
//! - paint with anything but the theme's roles, which callers pass in;
//! - grow without bound: the glyph cache and the font database are `alpheus-paint`'s, capped;
//! - allocate per frame.
//!
//! See: docs/ARCHITECTURE.md ("The core"), docs/features/themes.md (the roles and the hues).

mod boxes;
mod grid_paint;
mod on_block;
mod pieces;
mod plot;
mod round;
mod shapes;

use crate::grid::{Hue, Tint};
use alpheus_common::theme::{Rgb, Roles};
pub use grid_paint::GridPaint;
pub use on_block::{OnBlock, in_state};
pub use pieces::{Fill, Pieces, underlined};
pub use plot::{BODY_ALPHA, plot};
pub use round::{CLEAR, Px, fitted_radius, over, round_block, round_corners};
pub use shapes::{CARD_RADIUS, OFF_TRACK_ALPHA, row_y};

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
