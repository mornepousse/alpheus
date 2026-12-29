//! `Background`, the bar's shapes: everything of a style that is not text.
//!
//! The per-style background and line passes that `Fonts::paint_bar` runs around the text pass and the
//! anti-aliased corner masks (cached per radius and scale, a few hundred bytes each); the opaque
//! region each style claims is `bar_geometry.rs`. Pixels are premultiplied ARGB8888, as `wl_shm`
//! takes them (bytes B, G, R, A).
//!
//! Never:
//! - ask for blur or any other compositor effect: a layer rule of the user's does that
//!   (docs/features/themes.md);
//! - keep a mask that is not used: they are cached per radius and scale, and the memory suite's
//!   `startup_pss_per_style` and `style_switches_no_growth` measure what they cost;
//! - paint with anything but the theme's roles
//!   (`the_daemon_paints_with_roles_never_the_legacy_palette`).
//!
//! See: docs/features/themes.md ("Bar styles"), docs/measurements.md (the per-style figures and
//! the 48 switches).

use crate::layout::grid::group::Group;
use crate::layout::grid::style::Style;
use crate::paint::canvas::Canvas;
use alpheus_common::theme::roles::Roles;
use alpheus_common::theme::settings::module_colors::ModuleColors;
use alpheus_common::theme::settings::style::BarStyle;
pub use alpheus_paint::pixels::cell_edge;
use alpheus_paint::pixels::{fill_rect, premultiplied};

/// Alpha of `underline`'s glow at its brightest, over the line.
const GLOW_ALPHA: f32 = 0.22;

/// How much of the band's height the glow climbs, from the bottom (the mockup's `70%`).
const GLOW_REACH: f32 = 0.7;

/// What the bar's background pass needs besides the grid and the roles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Background<'a> {
    pub style: BarStyle,
    /// `ghost`'s veil alpha scale, 0.3..=1.0 (theme.toml's `opacity`).
    pub opacity: f32,
    pub module_colors: ModuleColors,
    /// The grid's blocks (`Grid::groups`).
    pub groups: &'a [Group],
    /// `dividers`: the first cell of the block under the pointer, which gets `pill_bg`; None
    /// under any other style and when the pointer is off the blocks.
    pub hovered: Option<u16>,
}

/// `underline`'s background: the bar on `bar_bg`, nothing under the blocks (the lines mark them).
pub fn underline_blocks(px: &mut [u8], width: u32, height: u32, roles: &Roles) {
    fill_rect(px, width, height, (0, width), (0, height), premultiplied(roles.bar_bg, 255));
}

/// `underline`'s lines, over the cell backgrounds and under the text pass, per group in its hue
/// (`accent` without one, whatever the module colours say):
/// - a glow above the line: the hue over what is there, alpha `GLOW_ALPHA` at the line fading
///   linearly to nothing at `GLOW_REACH` of the band's height;
/// - two logical px of line, just above the bar's bottom border; `accent` instead under the
///   active workspace (the `Style::ACTIVE` cells);
/// - the one logical px bottom line in the border colour across the bar.
pub(crate) fn underline_lines(canvas: &mut Canvas<'_>, active: impl Iterator<Item = (u16, u16)>) {
    let (width, height, scale, advance, roles, bg) =
        (canvas.width(), canvas.band(), canvas.scale(), canvas.advance(), canvas.roles(), canvas.bg());
    let px = canvas.px();
    let edge = |col: u16| cell_edge(col, advance);
    let s = scale.max(1) as u32;
    let line = (height.saturating_sub(s), height);
    let under = (height.saturating_sub(s.saturating_mul(3)), height.saturating_sub(s));
    fill_rect(px, width, height, (0, width), line, premultiplied(roles.border_over(roles.bar_bg), 255));
    let reach = height as f32 * GLOW_REACH;
    for g in bg.groups {
        let hue = match g.hue {
            Some(h) => alpheus_surface::paint::color::color(roles, roles.bar_bg, crate::layout::grid::tint::Tint::Hue(h)),
            None => roles.accent,
        };
        let x = (edge(g.start).min(width), edge(g.end).min(width));
        let src = premultiplied(hue, 255);
        for y in (height as f32 - reach).ceil() as u32..under.0 {
            let d = height as f32 - y as f32 - 0.5;
            let k = (GLOW_ALPHA * (1.0 - d / reach).max(0.0) * 255.0).round() as u8;
            if k == 0 {
                continue;
            }
            for xx in x.0..x.1 {
                let o = (y as usize * width as usize + xx as usize) * 4;
                if let Some(d) = px.get_mut(o..o + 4) {
                    let p = crate::paint::styles::blocks::over(src, [d[0], d[1], d[2], d[3]], k);
                    d.copy_from_slice(&p);
                }
            }
        }
        fill_rect(px, width, height, x, under, src);
    }
    let accent = premultiplied(roles.accent, 255);
    for (start, end) in active {
        fill_rect(px, width, height, (edge(start), edge(end)), under, accent);
    }
}

/// The runs of `Style::ACTIVE` cells in `cells`, as [start, end) columns: the active workspace.
pub fn active_runs(cells: &[crate::layout::grid::cell::Cell]) -> impl Iterator<Item = (u16, u16)> + '_ {
    let mut col = 0usize;
    std::iter::from_fn(move || {
        while col < cells.len() && cells[col].style != Style::ACTIVE {
            col += 1;
        }
        if col >= cells.len() {
            return None;
        }
        let start = col;
        while col < cells.len() && cells[col].style == Style::ACTIVE {
            col += 1;
        }
        Some((start as u16, col as u16))
    })
}
