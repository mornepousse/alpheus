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

use crate::layout::grid::gauge::Gauge;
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

/// Subtle 2 logical px accent underline beneath the active workspace (`Decoration::Clean`: `calm`,
/// `scrim` and `veil`), with no bottom rule across the rest of the bar and no glow.
pub(crate) fn active_underline(canvas: &mut Canvas<'_>, active: impl Iterator<Item = (u16, u16)>) {
    let (width, height, scale, advance, roles) = (canvas.width(), canvas.band(), canvas.scale(), canvas.advance(), canvas.roles());
    let px = canvas.px();
    let s = scale.max(1) as u32;
    let thick = s.saturating_mul(2).min(height);
    let y = (height.saturating_sub(thick), height);
    let inset = (advance * 0.45).round() as u32;
    let accent = premultiplied(roles.accent, 255);
    for (start, end) in active {
        let mut x0 = cell_edge(start, advance).min(width);
        let mut x1 = cell_edge(end, advance).min(width);
        if end.saturating_sub(start) >= 2 && x1.saturating_sub(x0) > inset.saturating_mul(2).saturating_add(s) {
            x0 += inset;
            x1 -= inset;
        }
        fill_rect(px, width, height, (x0, x1), y, accent);
    }
}

/// Inline 3 logical px horizontal micro-bars (`[resources] display = "bars" | "auto"`), centred
/// vertically on the bar so they add zero vertical height even on an 18 px bar.
pub(crate) fn draw_gauges(canvas: &mut Canvas<'_>, gauges: &[Gauge]) {
    let (width, height, scale, advance, roles) = (canvas.width(), canvas.band(), canvas.scale(), canvas.advance(), canvas.roles());
    let px = canvas.px();
    let s = scale.max(1) as u32;
    let h = s.saturating_mul(3).min(height).max(1);
    let y0 = (height.saturating_sub(h)) / 2;
    let y1 = y0.saturating_add(h);
    let track = premultiplied(roles.fg_dim, 68);
    for g in gauges {
        let x0 = cell_edge(g.start, advance).min(width);
        let x1 = cell_edge(g.end, advance).min(width);
        let span = x1.saturating_sub(x0);
        if span == 0 {
            continue;
        }
        let filled = if g.percent == 0 {
            0
        } else {
            ((u64::from(span) * u64::from(g.percent.min(100)) + 50) / 100).max(u64::from(s.saturating_mul(2)).min(u64::from(span))) as u32
        };
        let fill_rgb = alpheus_surface::paint::color::color(roles, roles.bar_bg, g.style.fg);
        let fill_px = premultiplied(fill_rgb, 230);
        blend_rect(px, width, height, (x0, x1), (y0, y1), track);
        if filled > 0 {
            blend_rect(px, width, height, (x0, x0.saturating_add(filled).min(x1)), (y0, y1), fill_px);
        }
    }
}

/// Alpha-composites a premultiplied colour `src` over the pixels in `[x.0, x.1) × [y.0, y.1)`,
/// preserving translucent bar backgrounds (`scrim`, `veil`, `ghost`).
fn blend_rect(px: &mut [u8], width: u32, height: u32, x: (u32, u32), y: (u32, u32), src: [u8; 4]) {
    let x1 = x.1.min(width);
    let y1 = y.1.min(height);
    let inv = 255u32.saturating_sub(u32::from(src[3]));
    for row in y.0.min(y1)..y1 {
        let base = row as usize * width as usize;
        for col in x.0.min(x1)..x1 {
            let o = (base + col as usize) * 4;
            if let Some(d) = px.get_mut(o..o + 4) {
                for i in 0..4 {
                    d[i] = (u32::from(src[i]) + (u32::from(d[i]) * inv + 127) / 255).min(255) as u8;
                }
            }
        }
    }
}
