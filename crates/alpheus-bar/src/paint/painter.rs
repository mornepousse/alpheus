//! `BarPaint`, the grid drawn into a shared-memory buffer, cell by cell.
//!
//! Each cell's background first, then a glyph shaped by cosmic-text and placed at the left edge of
//! its cell, so the grid stays aligned even when a fallback face (emoji, CJK) has a different
//! advance. The buffer is ARGB8888 as `wl_shm` takes it (bytes B, G, R, A), premultiplied. The
//! per-style background and line passes are in `background.rs`, which this file runs around the
//! text pass. The painting a flat grid and a boxed surface need (`GridPaint`, `plot`, the shapes)
//! is `alpheus-surface`'s, re-exported here.
//!
//! Bounded memory is the font stack's, in `alpheus-paint` (`fonts.rs`: the font database holds only
//! the faces that prove useful, the glyph cache and the shape memo are cleared past `MAX_CACHE`
//! entries); this file only draws through it. A character with no glyph in the family or any
//! fallback is not drawn at all, rather than drawn as the resolved face's `.notdef` box; its cell
//! keeps the width `Grid::write` gave it.
//!
//! Never:
//! - paint with anything but the theme's sixteen roles
//!   (`the_daemon_paints_with_roles_never_the_legacy_palette`);
//! - grow without bound: the cache and the database are the two that could, and both are capped
//!   (in `alpheus-paint`);
//! - block or allocate per frame beyond the pool the surface owns (the memory suite's PSS tests
//!   per popup and per style measure it).
//!
//! See: docs/ARCHITECTURE.md ("The core"), docs/features/themes.md (the styles and their passes),
//! docs/features/resources.md (the graphs), docs/measurements.md (the per-style figures).

use super::background::{self, Background};
use super::look::Look;
use super::spans::MAX_SKIPPED;
use super::styles::blocks::{MAX_INKS, OnBlock};
use super::styles::{blocks, floating, halo, powerline, roundcaps, split};
use super::{decorations, surfaces};
use crate::layout::grid::Grid;
use crate::layout::grid::group::Group;
use crate::layout::grid::tint::Tint;
use crate::layout::placement::{band_inset, band_top, shadow_rows, shadowed};
use alpheus_common::theme::rgb::Rgb;
use alpheus_common::theme::roles::Roles;
use alpheus_common::theme::settings::style::BarStyle;
use alpheus_common::theme::settings::style::decoration::Decoration;
use alpheus_paint::fonts::Fonts;
use alpheus_paint::pixels::fill;
use alpheus_surface::paint::color::color;
use alpheus_surface::paint::fill::Fill;
use alpheus_surface::paint::pieces::{Pieces, underlined};

/// Which cell backgrounds `cell_backgrounds` keeps inside a block.
#[derive(Debug, Clone, Copy)]
pub(super) enum Clip<'a> {
    /// No block: every cell background over the band's whole height (flat, underline, floating
    /// without pills, the boxed surfaces).
    None,
    /// Every group is a block (islands, powerline): a cell background stays inside its
    /// block, and a cell outside every block gets none. A `Tint::Pill` cell on a block whose fill is
    /// `pill_bg` is painted `raised` (`on_pill_bg`).
    Blocks(&'a Background<'a>),
    /// Only the hued groups are blocks (floating's pills): a cell in one stays inside it, a cell on
    /// the bar itself is painted as under `None`.
    Hued(&'a [Group]),
    /// Underline: as `None`, but the active workspace gets no fill (`underlined`).
    Underline,
}

/// The bar's painting a `Fonts` does, in its style: the one painting that needs the bar's
/// `Background` and `placement`, so the one the lock never calls.
pub trait BarPaint {
    /// A bar in its style:
    /// - the style's background pass;
    /// - the cell backgrounds (under the block styles, clipped to their block: its x span, and
    ///   under islands and floating's pills its inset rows);
    /// - the edges pass of islands and the band styles (rounded corners, borders, the shadow) and
    ///   their surface's overlay (`surfaces`), and underline's lines, over the cell backgrounds;
    /// - last the glyphs, in the pills inks under the block styles: no glyph pixel is ever erased.
    ///
    /// Under floating the bar's band is the surface minus its shadow rows (`placement::shadow_rows`):
    /// the text never reaches the shadow. Under `flat` it paints exactly what `paint` paints, byte
    /// for byte.
    #[expect(clippy::too_many_arguments, reason = "a painter's call: the pixel buffer, its size and what is drawn")]
    fn paint_bar(&mut self, grid: &Grid, roles: &Roles, bg: &Background, px: &mut [u8], width: u32, height: u32, scale: i32);

    /// `paint_bar` without the glyphs of the cells in the `skipped` [start, end) columns (at most
    /// `MAX_SKIPPED` runs): for `BarFrame`, which keeps those columns from its last frame.
    fn paint_bar_skipping(
        &mut self,
        grid: &Grid,
        roles: &Roles,
        bg: &Background,
        px: &mut [u8],
        size: (u32, u32, i32),
        skipped: &[(u16, u16)],
    );
}

/// What the bar's painting adds to the cell loops of `alpheus-surface`: its blocks' clipping.
trait BarCells {
    /// The backgrounds of `grid`'s cells that differ from the surface's (`base`). A cell inside a
    /// block (`clip`) stays inside its x span and the block's `rows` [top, bottom); a cell on the
    /// bar itself takes the band's whole height.
    #[expect(clippy::too_many_arguments, reason = "a painter's call: the pixel buffer, its size and what is drawn")]
    fn cell_backgrounds(
        &self,
        grid: &Grid,
        roles: &Roles,
        base: Rgb,
        px: &mut [u8],
        width: u32,
        height: u32,
        x0: u32,
        rows: (u32, u32),
        clip: Clip,
    );
}

/// Cell under a point (x in logical px, like the Wayland pointer).
pub fn column_under(x_logical: f64, scale: i32, advance: f32) -> u16 {
    if advance <= 0.0 || x_logical <= 0.0 {
        return 0;
    }
    ((x_logical * f64::from(scale.max(1))) / f64::from(advance)).floor().min(f64::from(u16::MAX)) as u16
}

/// A cell background `t` on a surface of `pill_bg` (a block of the block styles, underline's
/// blocks): `Tint::Pill` there would vanish, so it is painted one step up, `raised` — a workspace
/// visible on another output (`Style::SURFACE`) stays told apart. Any other tint is its own.
fn on_pill_bg(roles: &Roles, t: Tint) -> Rgb {
    if t == Tint::Pill { roles.raised } else { color(roles, roles.pill_bg, t) }
}

/// The physical rows `(top, bottom)` the bar's band takes inside a surface `surface_height` rows
/// tall at `scale`: all of it, except under the styles that float, which keep the shadow rows
/// (`placement::shadow_rows`) below, and `halo`, which also keeps its glow's rows above. Every pass draws the band through it.
pub(crate) fn band_rows(style: BarStyle, surface_height: u32, scale: i32) -> (u32, u32) {
    let e = scale.max(1) as u32;
    if shadowed(style) {
        (band_top(style).saturating_mul(e), surface_height.saturating_sub(shadow_rows(style).saturating_mul(e)))
    } else {
        (0, surface_height)
    }
}

/// The bar's band background pass; the rows the cells' backgrounds may fill.
fn band_background(
    px: &mut [u8],
    (width, band): (u32, u32),
    (scale, advance): (i32, f32),
    roles: &Roles,
    (bg, grid): (&Background, &Grid),
    look: &Look,
) -> (u32, u32) {
    let mut rows = (0, band);
    match look.outside() {
        _ if look.underline() => background::underline_blocks(px, width, band, roles),
        Some(outside) => {
            blocks::background(px, width, band, scale, advance, roles, bg, outside);
            rows = blocks::island_y(band, scale);
        }
        None if blocks::round_caps(bg) => roundcaps::background(px, width, band, advance, roles, bg, grid.split()),
        None if look.arrows() => powerline::background(px, width, band, advance, roles, bg, grid.split()),
        None if look.floating() => {
            floating::background(px, width, band, scale, advance, roles, bg, grid.cells());
            rows = blocks::island_y(band, scale);
        }
        None => fill(px, width, 0, width, band, roles.bar_bg),
    }
    rows
}

/// The floating look's whole surface: the bar's ends, its pills blocks, and the shadow below the band.
fn band_edges(
    masks: &mut alpheus_paint::masks::mask_cache::MaskCache,
    (px, above): (&mut [u8], &mut [u8]),
    (width, height, band): (u32, u32, u32),
    (scale, advance): (i32, f32),
    roles: &Roles,
    (bg, grid): (&Background, &Grid),
    (split_look, bands): (bool, &[Option<split::Band>; 3]),
) {
    if split_look {
        split::edges(masks, px, (width, height, band), scale, advance, roles, bg, bands);
        split::lift(above, width, bands, |col| background::cell_edge(col, advance), roles);
    } else {
        floating::edges(masks, px, width, height, band, scale, advance, roles, bg);
    }
    surfaces::overlay(masks, px, width, band, scale, roles, bg);
    decorations::edges(masks, px, width, band, scale, advance, roles, bg, grid.cells());
}

/// The glyph blocks of a frame: first a hidden one per run of columns in `skipped` (a column's
/// first block wins), then the style's inks. No inks unless pills applies (`blocks::pills`): the
/// other styles draw their glyphs in the foreground role.
fn glyph_blocks(grid: &Grid, roles: &Roles, bg: &Background, skipped: &[(u16, u16)]) -> ([OnBlock; MAX_INKS + MAX_SKIPPED], usize) {
    let (inks, m) = match bg.style.parts().decoration {
        Decoration::Chips | Decoration::Dots => decorations::icon_inks(grid.cells(), roles, bg),
        _ => blocks::pill_inks(roles, bg),
    };
    let black = Rgb(0, 0, 0);
    let mut on = [OnBlock { start: 0, end: 0, ink: black, muted: black, hidden: true }; MAX_INKS + MAX_SKIPPED];
    let n = skipped.len().min(MAX_SKIPPED);
    for (to, &(start, end)) in on.iter_mut().zip(&skipped[..n]) {
        (to.start, to.end) = (start, end);
    }
    on[n..n + m].copy_from_slice(&inks[..m]);
    (on, n + m)
}

impl BarPaint for Fonts {
    fn paint_bar(&mut self, grid: &Grid, roles: &Roles, bg: &Background, px: &mut [u8], width: u32, height: u32, scale: i32) {
        self.paint_bar_skipping(grid, roles, bg, px, (width, height, scale), &[]);
    }

    fn paint_bar_skipping(
        &mut self,
        grid: &Grid,
        roles: &Roles,
        bg: &Background,
        px: &mut [u8],
        size: (u32, u32, i32),
        skipped: &[(u16, u16)],
    ) {
        let (width, height, scale) = size;
        if px.len() < (width as usize) * (height as usize) * 4 {
            return; // inconsistent buffer: do nothing rather than panic
        }
        self.set_scale(scale);
        let advance = self.advance;
        let edge = |col: u16| background::cell_edge(col, advance);
        let parts = bg.style.parts();
        let look = Look::of(bg);
        // `halo` paints its bar as floating does into a buffer as wide as the band, then moves it
        // in place (`halo::place`): the passes below see that smaller buffer.
        let (full_w, full_h) = (width, height);
        let (top, bottom) = band_rows(bg.style, height, scale);
        let inset = band_inset(bg.style) * scale.max(1) as u32;
        if inset > 0 && width <= 2 * inset {
            px[..(width as usize) * (height as usize) * 4].fill(0);
            return;
        }
        // `notch`: the clock's tab reaches the surface's top, above the band. Those rows are
        // `above`; every pass below sees the surface from the band down.
        let lead = if inset == 0 { top.min(height) } else { 0 };
        let (above, px) = px.split_at_mut(lead as usize * width as usize * 4);
        above.fill(0);
        let (width, height, band) = (width.saturating_sub(2 * inset), height.saturating_sub(top), bottom.saturating_sub(top));
        let bands = if look.split() { split::bands(parts.shape, bg.groups, grid.split(), grid.centred()) } else { [None; 3] };
        // Rows the shape leaves under the band (a split shape with floating's placement): clear.
        if !look.floating() && band < height {
            px[(band as usize) * (width as usize) * 4..(height as usize) * (width as usize) * 4].fill(0);
        }
        let rows = band_background(px, (width, band), (scale, advance), roles, (bg, grid), &look);
        let clip = look.clip(bg);
        self.cell_backgrounds(grid, roles, roles.bar_bg, px, width, band, 0, rows, clip);
        if let Some(outside) = look.outside() {
            blocks::round_islands(&mut self.masks, px, width, band, scale, advance, roles, bg, outside);
        }
        if look.floating() {
            let at = (width, height, band);
            band_edges(&mut self.masks, (px, above), at, (scale, advance), roles, (bg, grid), (look.split(), &bands));
        }
        if look.underline() {
            // Over the cell backgrounds, under the glyphs: a descender is never cut.
            background::underline_lines(px, width, band, roles, bg, background::active_runs(grid.cells()), edge, self.scale);
        }
        let (on, n) = glyph_blocks(grid, roles, bg, skipped);
        self.glyphs(grid, roles, roles.bar_bg, px, width, band, 0, &on[..n], parts.decoration == Decoration::Underline);
        if inset > 0 {
            halo::place(&mut self.masks, px, full_w, full_h, width, band, inset, scale, roles);
        }
    }
}

impl BarCells for Fonts {
    fn cell_backgrounds(
        &self,
        grid: &Grid,
        roles: &Roles,
        base: Rgb,
        px: &mut [u8],
        width: u32,
        height: u32,
        x0: u32,
        rows: (u32, u32),
        clip: Clip,
    ) {
        let advance = self.advance;
        self.fill_cells(grid, px, width, height, x0, |col, c| {
            let style = if matches!(clip, Clip::Underline) { underlined(c.style) } else { c.style };
            if style.bg == Tint::Bg {
                return Fill::None;
            }
            let holds = |g: &&Group| usize::from(g.start) <= col && col < usize::from(g.end);
            let mut ink = color(roles, base, style.bg);
            let block = match clip {
                Clip::None | Clip::Underline => None,
                Clip::Blocks(bg) => match bg.groups.iter().enumerate().find(|(_, g)| holds(g)) {
                    Some((i, g)) => {
                        let otherwise = if matches!(bg.style.parts().decoration, Decoration::Arrows | Decoration::RoundCaps) {
                            powerline::base(roles, bg.groups, i)
                        } else {
                            roles.pill_bg
                        };
                        if blocks::block_fill(roles, bg, g, otherwise) == roles.pill_bg {
                            ink = on_pill_bg(roles, style.bg);
                        }
                        Some(g)
                    }
                    None => return Fill::None,
                },
                Clip::Hued(groups) => groups.iter().filter(|g| g.hue.is_some()).find(holds),
            };
            match block {
                // A guard only: a cell's edges and its block's come from the same rounding
                // (`cell_edge`), so the cell already lies inside the block's span.
                Some(g) => Fill::Within { ink, x: blocks::block_x(g, advance), y: rows },
                None => Fill::Whole(ink),
            }
        });
    }
}
