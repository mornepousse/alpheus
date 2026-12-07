//! The grid drawn into a shared-memory buffer, cell by cell.
//!
//! Each cell's background first, then a glyph shaped by cosmic-text and placed at the left edge of
//! its cell, so the grid stays aligned even when a fallback face (emoji, CJK) has a different
//! advance. The buffer is ARGB8888 as `wl_shm` takes it (bytes B, G, R, A), premultiplied. The
//! per-style background and line passes are in `background.rs`, which this file runs around the
//! text pass; `plot` draws the resources popup's graphs, whose columns are whole pixels so they
//! tile exactly at any scale.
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

pub(crate) mod blocks;
#[cfg(test)]
mod decoration_tests;
mod decorations;
#[cfg(test)]
pub(crate) mod doc_renders;
pub(crate) mod floating;
mod halo;
#[cfg(test)]
mod halo_tests;
#[cfg(test)]
mod join_tests;
mod powerline;
mod roundcaps;
#[cfg(test)]
mod shape_tests;
pub(crate) mod split;
#[cfg(test)]
mod split_tests;
#[cfg(test)]
mod style_tests;
#[cfg(test)]
mod surface_tests;
mod surfaces;

use crate::background;
pub use crate::background::{Background, BarGeometry, Rect, opaque_rects};
#[cfg(test)]
use crate::config::FontConfig;
use crate::grid::{CONT, Grid, Group, Hue, Style, Tint};
use crate::list::{Boxed, EIGHTHS, Edge, Graph, Shape, ShapeKind};
use crate::placement::{band_inset, band_top, shadow_rows, shadowed};
use alpheus_common::theme::settings::{BarStyle, Decoration, Shape as StyleShape};
use alpheus_common::theme::{Rgb, Roles};
#[cfg(test)]
use alpheus_paint::fonts::attrs;
use alpheus_paint::fonts::blend;
pub use alpheus_paint::fonts::{Fonts, MAX_CACHE};
#[cfg(test)]
use alpheus_paint::fonts::{find_replacement, no_upright_face};
use alpheus_paint::frame::{CHIP_INSET, draw_frame};
pub use alpheus_paint::frame::{Frame, FrameInk, Ink};
pub use alpheus_paint::overlay::columns;
use alpheus_paint::pixels::{fill, mix, pixel, rect};
use blocks::OnBlock;
use cosmic_text::Color;
#[cfg(test)]
use cosmic_text::{Shaping, Weight, fontdb};
#[cfg(test)]
use std::path::{Path, PathBuf};

/// Logical px radii of a box's shapes (`ShapeKind`): a card, a chip, the selection's band.
const CARD_RADIUS: u32 = 6;
const CHIP_RADIUS: u32 = 4;
const BAND_RADIUS: u32 = 5;
/// How much of `fg_dim` an off switch's track takes over the surface under it, in percent.
const OFF_TRACK_ALPHA: u16 = 70;
/// How much of `fg_dim` a tool's tile's ring takes over the surface under it, in percent (its fill
/// stays `pill_bg`, dark enough under its glyph on every surface).
const TILE_RING_ALPHA: u16 = 70;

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

/// A shape's fill on a surface of `base`: a card `raised`, a chip its tint, the band the
/// selection's, a tile `pill_bg` (inside a ring `paint_shapes` draws), a switch's track green when
/// on and `pill_bg` when off (`paint_shapes` paints an off track `fg_dim` over what lies under it
/// instead).
fn shape_fill(r: &Roles, base: Rgb, kind: ShapeKind) -> Rgb {
    match kind {
        ShapeKind::Card => r.raised,
        ShapeKind::Chip(t) => color(r, base, t),
        ShapeKind::Band => color(r, base, Tint::Selection),
        ShapeKind::Switch(on) => color(r, base, if on { Tint::Hue(Hue::Green) } else { Tint::Pill }),
        ShapeKind::Tile => r.pill_bg,
    }
}

/// The columns a shape spans: a switch is always two cells.
fn shape_columns(sh: &Shape) -> u16 {
    match sh.kind {
        ShapeKind::Switch(_) => 2,
        ShapeKind::Card | ShapeKind::Chip(_) | ShapeKind::Band | ShapeKind::Tile => sh.width,
    }
}

/// Whether `sh` lies under the cell at `row`, `col`.
fn covers(sh: &Shape, row: usize, col: usize) -> bool {
    let cols = usize::from(sh.col)..usize::from(sh.col) + usize::from(shape_columns(sh));
    (sh.row..sh.row.saturating_add(usize::from(sh.rows))).contains(&row) && cols.contains(&col)
}

/// Cell under a point (x in logical px, like the Wayland pointer).
pub fn column_under(x_logical: f64, scale: i32, advance: f32) -> u16 {
    if advance <= 0.0 || x_logical <= 0.0 {
        return 0;
    }
    ((x_logical * f64::from(scale.max(1))) / f64::from(advance)).floor().min(f64::from(u16::MAX)) as u16
}

/// Which cell backgrounds `cell_backgrounds` keeps inside a block.
#[derive(Debug, Clone, Copy)]
enum Clip<'a> {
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

/// A cell background `t` on a surface of `pill_bg` (a block of the block styles, underline's
/// blocks): `Tint::Pill` there would vanish, so it is painted one step up, `raised` — a workspace
/// visible on another output (`Style::SURFACE`) stays told apart. Any other tint is its own.
fn on_pill_bg(roles: &Roles, t: Tint) -> Rgb {
    if t == Tint::Pill { roles.raised } else { color(roles, roles.pill_bg, t) }
}

/// A cell's style under `underline` (2026-10-08): the active workspace has no fill, its text
/// is `accent`; the 2 px accent underline marks it. Every other style is the cell's own.
fn underlined(s: Style) -> Style {
    if s == Style::ACTIVE { Style { fg: Tint::Accent, bg: Tint::Bg, bold: s.bold } } else { s }
}

/// Share of a graph's ink (percent) in the body under its line.
pub(crate) const BODY_ALPHA: u16 = 40;

/// Draws `g`'s series in the physical-pixel rectangle `area` = (x0, y0, x1, y1) of `px`
/// (`width` x `height`), clipped to the buffer. The baseline takes the bottom `stroke` rows of the
/// area and the bodies stand on it. Point `i` of `n` covers `[W*i/n, W*(i+1)/n)` columns, so the
/// blocks tile the width exactly; only exact colours are written (crisp at any scale).
#[allow(clippy::too_many_arguments)]
pub(crate) fn plot(
    px: &mut [u8],
    width: u32,
    height: u32,
    area: (u32, u32, u32, u32),
    g: &Graph,
    roles: &Roles,
    base: Rgb,
    stroke: u32,
    scale: i32,
) {
    let (x0, y0, x1, y1) = area;
    if x1 <= x0 || y1 <= y0 || px.len() < width as usize * height as usize * 4 {
        return;
    }
    let bottom = y1.saturating_sub(stroke).max(y0);
    rect(px, width, height, (x0, x1), (bottom, y1), roles.border_over(base));
    let (w, full, tick) = (u64::from(x1 - x0), u64::from(bottom - y0), scale.max(1) as u32);
    // The filled series first, then the lines, over them.
    for fill in [true, false] {
        for s in g.series.iter().filter(|s| s.fill == fill) {
            let n = s.points.len() as u64;
            let ink = color(roles, base, s.ink);
            for (i, v) in s.points.iter().enumerate() {
                let Some(v) = v.filter(|v| *v > 0) else { continue };
                let (i, v) = (i as u64, u64::from(v.min(1000)));
                let (a, b) = (x0 + (w * i / n) as u32, x0 + (w * (i + 1) / n) as u32);
                let h = ((v * full / 1000) as u32).max(tick).min(bottom - y0);
                let top = bottom - h;
                if fill {
                    rect(px, width, height, (a, b), (top, bottom), mix(ink, base, BODY_ALPHA));
                }
                rect(px, width, height, (a, b), (top, (top + tick).min(bottom)), ink);
            }
        }
    }
}

/// The grid painting a `Fonts` does: the bar's cells and the boxed surfaces' rows. A trait here
/// (`Fonts` lives in `alpheus-paint`, which knows no grid), so call sites only gain a `use`.
pub trait GridPaint {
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
    #[allow(clippy::too_many_arguments)]
    fn paint_bar(&mut self, grid: &Grid, roles: &Roles, bg: &Background, px: &mut [u8], width: u32, height: u32, scale: i32);

    /// A bar: `grid` on `roles.bar_bg` — `flat`'s reference, which `paint_bar` reproduces byte for byte.
    fn paint(&mut self, grid: &Grid, roles: &Roles, px: &mut [u8], width: u32, height: u32, scale: i32);

    /// The frame of a box whose outermost content is `edge`, at `scale` (`Frame::new`,
    /// `Frame::around_shapes`), measured once per scale.
    fn boxed_frame(&mut self, scale: i32, edge: Edge) -> Frame;

    /// Paints a boxed surface `width` × `height` px: the surface's background, its rounded shapes
    /// (`paint_shapes`: cards, chips, the selection's band, switches), the rows' cells
    /// `frame.side` px from the left and `frame.top` from the top, each `row_height` px tall, the
    /// separator and divider lines, and last the frame, drawn at the surface's own edge (outside
    /// its rounded corners stays transparent). Rows that do not fit are not painted. The surface is
    /// `roles.popup_bg`, the lines `roles.border_over(popup_bg)`, the frame the same or `roles.urgent`
    /// (`frame_ink`).
    #[allow(clippy::too_many_arguments)]
    fn paint_boxed(
        &mut self,
        b: &Boxed,
        roles: &Roles,
        px: &mut [u8],
        width: u32,
        height: u32,
        row_height: u32,
        scale: i32,
        frame_ink: FrameInk,
    );
}

/// What the grid painting does in pieces, behind `GridPaint`.
trait Pieces {
    /// `grid`'s cells in a band `height` px tall, the first one `x0` px from the band's left edge:
    /// the cell backgrounds that differ from the surface's (`base`), then the glyphs (`glyphs`, with
    /// the pills inks `on`). The band's own background is the caller's.
    #[allow(clippy::too_many_arguments)]
    fn paint_cells(&mut self, grid: &Grid, roles: &Roles, base: Rgb, px: &mut [u8], width: u32, height: u32, x0: u32, on: &[OnBlock]);

    /// The backgrounds of `grid`'s cells that differ from the surface's (`base`). A cell inside a
    /// block (`clip`) stays inside its x span and the block's `rows` [top, bottom); a cell on the
    /// bar itself takes the band's whole height.
    #[allow(clippy::too_many_arguments)]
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

    /// `grid`'s glyphs. A glyph inside one of the `on` blocks (pills) takes the block's ink (its
    /// muted ink for a muted cell) unless its cell is in a state (`blocks::in_state`). Under
    /// `underline`, the active workspace's text is `accent` (`underlined`).
    #[allow(clippy::too_many_arguments)]
    fn glyphs(
        &mut self,
        grid: &Grid,
        roles: &Roles,
        base: Rgb,
        px: &mut [u8],
        width: u32,
        height: u32,
        x0: u32,
        on: &[OnBlock],
        underline: bool,
    );

    /// `b`'s shapes, in order, cut to the cells' area (a shape past the last row or column never
    /// reaches the frame's margin): each filled (`shape_fill`), then its corners rounded with the
    /// bar's masks onto what was under it.
    #[allow(clippy::too_many_arguments)]
    fn paint_shapes(
        &mut self,
        b: &Boxed,
        roles: &Roles,
        px: &mut [u8],
        width: u32,
        height: u32,
        row_height: u32,
        frame: &Frame,
        scale: i32,
    );

    /// `ch` in `ink`, its inked pixels centred in x ∈ [x.0, x.1) × y ∈ [y.0, y.1) (a tile's glyph,
    /// whatever its width: a wide one's whole ink is centred), `TILE_GLYPH_ZOOM` times the text's
    /// size, or the text's when that would not fit inside the tile's ring with a pixel to spare.
    /// Its pixels are read twice from the glyph cache, once to measure them and once to blend
    /// them. Whether it inked anything: a character no loaded face has draws nothing.
    #[allow(clippy::too_many_arguments)]
    fn centred_glyph(&mut self, ch: char, x: (u32, u32), y: (u32, u32), ink: Rgb, px: &mut [u8], width: u32, height: u32) -> bool;

    /// Fills x ∈ [x.0, x.1) × y ∈ [y.0, y.1), cut to `clip` (x and y spans), with `fill` and
    /// rounds its corners (`radius` logical px, fitted to its size) onto the colour its top left pixel had before.
    #[allow(clippy::too_many_arguments)]
    fn rounded(
        &mut self,
        px: &mut [u8],
        width: u32,
        height: u32,
        x: (u32, u32),
        y: (u32, u32),
        clip: ((u32, u32), (u32, u32)),
        fill: Rgb,
        radius: u32,
        scale: i32,
    );

    /// Row `i` of `b`'s glyphs, as `glyphs` draws a box's (no pills, no underline), each on the
    /// fill of the shape under its cell, `base` off every shape. A cell's own `Tint::Bg` is that
    /// fill: `cell_backgrounds` paints no `Tint::Bg` cell, so the shape stays behind it, and a
    /// glyph in `Tint::Bg` is cut in the shape's colour. A cell with a background of its own
    /// cuts its glyph in that background, shape or not.
    #[allow(clippy::too_many_arguments)]
    fn boxed_glyphs(&mut self, b: &Boxed, i: usize, row: &Grid, roles: &Roles, base: Rgb, px: &mut [u8], width: u32, height: u32, x0: u32);
}

/// The physical row of `slot`'s top in a box whose first slot starts at `top`, drawn `nudge`
/// eighths of a row (`EIGHTHS`) lower (negative: higher). The painter and the hit test share it:
/// a click lands on the row drawn under it.
pub(crate) fn row_y(top: u32, slot: usize, nudge: i16, row_height: u32) -> u32 {
    let shift = (i64::from(nudge) * i64::from(row_height)).div_euclid(i64::from(EIGHTHS));
    let y =
        i64::from(top).saturating_add(i64::try_from(slot).unwrap_or(i64::MAX).saturating_mul(i64::from(row_height))).saturating_add(shift);
    u32::try_from(y.max(0)).unwrap_or(u32::MAX)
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

impl GridPaint for Fonts {
    fn paint_bar(&mut self, grid: &Grid, roles: &Roles, bg: &Background, px: &mut [u8], width: u32, height: u32, scale: i32) {
        if px.len() < (width as usize) * (height as usize) * 4 {
            return; // inconsistent buffer: do nothing rather than panic
        }
        self.set_scale(scale);
        let advance = self.advance;
        let edge = |col: u16| background::cell_edge(col, advance);
        let parts = bg.style.parts();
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
        // The floating look: the band drawn by `floating` and `surfaces`, its edges and shadow by
        // `floating::edges`.
        // The split shapes (two bands, wings, tab, notch) are drawn the same way, then cut into
        // their bands by `split::edges`.
        let split_look = matches!(parts.shape, StyleShape::TwoBands | StyleShape::Wings | StyleShape::Tab | StyleShape::Notch);
        let floating_look = parts.shape == StyleShape::Band || split_look;
        let bands = if split_look { split::bands(parts.shape, bg.groups, grid.split(), grid.centred()) } else { [None; 3] };
        // Islands: transparent around the blocks.
        let outside = (parts.shape == StyleShape::Islands).then_some(blocks::CLEAR);
        let arrows = matches!(parts.decoration, Decoration::Arrows | Decoration::RoundCaps);
        // Rows the shape leaves under the band (a split shape with floating's placement): clear.
        if !floating_look && band < height {
            px[(band as usize) * (width as usize) * 4..(height as usize) * (width as usize) * 4].fill(0);
        }
        let mut rows = (0, band);
        match outside {
            _ if parts.decoration == Decoration::Underline => background::underline_blocks(px, width, band, roles),
            Some(outside) => {
                blocks::background(px, width, band, scale, advance, roles, bg, outside);
                rows = blocks::island_y(band, scale);
            }
            None if blocks::round_caps(bg) => roundcaps::background(px, width, band, advance, roles, bg, grid.split()),
            None if arrows => powerline::background(px, width, band, advance, roles, bg, grid.split()),
            None if floating_look => {
                floating::background(px, width, band, scale, advance, roles, bg, grid.cells());
                rows = blocks::island_y(band, scale);
            }
            None => fill(px, width, 0, width, band, roles.bar_bg),
        }
        // The block styles keep a cell background inside its block; flat, underline and
        // floating without pills draw no block and clip nothing.
        let clip = if outside.is_some() || arrows {
            Clip::Blocks(bg)
        } else if parts.decoration == Decoration::Underline {
            Clip::Underline
        } else if floating_look && decorations::draws_blocks(bg) {
            Clip::Blocks(bg)
        } else if floating_look && blocks::pills(bg) {
            Clip::Hued(bg.groups)
        } else {
            Clip::None
        };
        self.cell_backgrounds(grid, roles, roles.bar_bg, px, width, band, 0, rows, clip);
        if let Some(outside) = outside {
            blocks::round_islands(&mut self.masks, px, width, band, scale, advance, roles, bg, outside);
        }
        if floating_look {
            // The whole surface: the bar's ends, its pills blocks, and the shadow below the band.
            if split_look {
                split::edges(&mut self.masks, px, (width, height, band), scale, advance, roles, bg, &bands);
                split::lift(above, width, &bands, edge, roles);
            } else {
                floating::edges(&mut self.masks, px, width, height, band, scale, advance, roles, bg);
            }
            surfaces::overlay(&mut self.masks, px, width, band, scale, roles, bg);
            decorations::edges(&mut self.masks, px, width, band, scale, advance, roles, bg, grid.cells());
        }
        if parts.decoration == Decoration::Underline {
            // Over the cell backgrounds, under the glyphs: a descender is never cut.
            background::underline_lines(px, width, band, roles, bg, background::active_runs(grid.cells()), edge, self.scale);
        }
        // No inks unless pills applies (`blocks::pills`): the other styles draw their glyphs in the
        // foreground role.
        let (on, n) = match parts.decoration {
            Decoration::Chips | Decoration::Dots => decorations::icon_inks(grid.cells(), roles, bg),
            _ => blocks::pill_inks(roles, bg),
        };
        self.glyphs(grid, roles, roles.bar_bg, px, width, band, 0, &on[..n], parts.decoration == Decoration::Underline);
        if inset > 0 {
            halo::place(&mut self.masks, px, full_w, full_h, width, band, inset, scale, roles);
        }
    }

    fn paint(&mut self, grid: &Grid, roles: &Roles, px: &mut [u8], width: u32, height: u32, scale: i32) {
        if px.len() < (width as usize) * (height as usize) * 4 {
            return; // inconsistent buffer: do nothing rather than panic
        }
        self.set_scale(scale);
        fill(px, width, 0, width, height, roles.bar_bg);
        self.paint_cells(grid, roles, roles.bar_bg, px, width, height, 0, &[]);
    }

    fn boxed_frame(&mut self, scale: i32, edge: Edge) -> Frame {
        self.frame_around(scale, edge == Edge::Shapes)
    }

    fn paint_boxed(
        &mut self,
        b: &Boxed,
        roles: &Roles,
        px: &mut [u8],
        width: u32,
        height: u32,
        row_height: u32,
        scale: i32,
        frame_ink: FrameInk,
    ) {
        if px.len() < (width as usize) * (height as usize) * 4 {
            return; // inconsistent buffer: do nothing rather than panic
        }
        let frame = self.boxed_frame(scale, b.edge).fitted(b.cells(), self.advance, row_height, (width, height));
        let base = roles.popup_bg;
        fill(px, width, 0, width, height, base);
        self.paint_shapes(b, roles, px, width, height, row_height, &frame, scale);
        let band = width as usize * row_height as usize * 4;
        let overlay = b.overlay.iter().map(|(slot, row)| (*slot, row));
        for (i, row) in b.rows.iter().enumerate().chain(overlay) {
            let start = row_y(frame.top, i, row.nudge(), row_height) as usize * width as usize * 4;
            let Some(slice) = px.get_mut(start..start + band) else { continue };
            self.cell_backgrounds(row, roles, base, slice, width, row_height, frame.side, (0, row_height), Clip::None);
            self.boxed_glyphs(b, i, row, roles, base, slice, width, row_height, frame.side);
        }
        // A selection band reaching the frame's top or bottom edge is as far from it as from the
        // sides: the first and last rows' coloured cells bleed into the vertical inset.
        let rows_end = row_y(frame.top, b.rows.len(), b.rows.last().map_or(0, Grid::nudge), row_height);
        let first = row_y(frame.top, 0, b.rows.first().map_or(0, Grid::nudge), row_height);
        let up = (frame.side.min(frame.top), first);
        let down = (rows_end, rows_end + frame.bottom.saturating_sub(frame.side));
        for (grid, (y0, y1)) in [(b.rows.first(), up), (b.rows.last(), down)] {
            for (col, c) in grid.map_or(&[][..], |g| g.cells()).iter().enumerate() {
                if c.style.bg != Tint::Bg {
                    let x = (frame.side + self.edge(col), frame.side + self.edge(col + 1));
                    rect(px, width, height, x, (y0, y1), color(roles, base, c.style.bg));
                }
            }
        }
        let ink = roles.border_over(base); // fg_dim at 40 % over the surface
        let (w, h, s) = (width, height, frame.stroke);
        for &r in &b.separators {
            let nudge = b.rows.get(r).map_or(0, Grid::nudge);
            let y = row_y(frame.top, r, nudge, row_height) + row_height.saturating_sub(s) / 2;
            rect(px, w, h, (s, w.saturating_sub(s)), (y, y + s), ink);
        }
        if let Some(c) = b.divider {
            let (left, right) = (self.edge(usize::from(c)), self.edge(usize::from(c) + 1));
            let x = frame.side + left + (right - left).saturating_sub(s) / 2;
            rect(px, w, h, (x, x + s), (s, h.saturating_sub(s)), ink);
        }
        let inset = 2 * scale.max(1) as u32;
        for g in &b.graphs {
            let x = (frame.side + self.edge(usize::from(g.col)), frame.side + self.edge(usize::from(g.col) + usize::from(g.width)));
            let y = (
                (frame.top + g.row as u32 * row_height + inset),
                (frame.top + (g.row as u32 + u32::from(g.rows)) * row_height).saturating_sub(inset),
            );
            plot(px, w, h, (x.0, y.0, x.1, y.1), g, roles, base, s, scale);
        }
        let edge = match frame_ink {
            FrameInk::Border => ink,
            FrameInk::Urgent => roles.urgent,
        };
        draw_frame(px, w, h, &frame, edge);
    }
}

impl Pieces for Fonts {
    fn paint_cells(&mut self, grid: &Grid, roles: &Roles, base: Rgb, px: &mut [u8], width: u32, height: u32, x0: u32, on: &[OnBlock]) {
        self.cell_backgrounds(grid, roles, base, px, width, height, x0, (0, height), Clip::None);
        self.glyphs(grid, roles, base, px, width, height, x0, on, false);
    }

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
        let edge = |col: usize| x0 + ((col as f32) * advance).round() as u32;
        for (col, c) in grid.cells().iter().enumerate() {
            let style = if matches!(clip, Clip::Underline) { underlined(c.style) } else { c.style };
            if style.bg == Tint::Bg {
                continue;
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
                    None => continue,
                },
                Clip::Hued(groups) => groups.iter().filter(|g| g.hue.is_some()).find(holds),
            };
            let (mut x, mut y) = ((edge(col), edge(col + 1)), (0, height));
            if let Some(g) = block {
                let (b0, b1) = blocks::block_x(g, advance);
                // A guard only: a cell's edges and its block's come from the same rounding
                // (`cell_edge`), so the cell already lies inside the block's span.
                x = (x.0.max(x0 + b0), x.1.min(x0 + b1));
                y = rows;
            }
            rect(px, width, height, x, y, ink);
        }
    }

    fn glyphs(
        &mut self,
        grid: &Grid,
        roles: &Roles,
        base: Rgb,
        px: &mut [u8],
        width: u32,
        height: u32,
        x0: u32,
        on: &[OnBlock],
        underline: bool,
    ) {
        let advance = self.advance;
        let edge = |col: usize| x0 + ((col as f32) * advance).round() as u32;
        for (col, c) in grid.cells().iter().enumerate() {
            if c.ch == ' ' || c.ch == CONT {
                continue;
            }
            let style = if underline { underlined(c.style) } else { c.style };
            let own = color(roles, base, style.fg);
            let over = on.iter().find(|b| usize::from(b.start) <= col && col < usize::from(b.end));
            if over.is_some_and(|b| b.hidden) {
                continue;
            }
            let ink =
                if blocks::in_state(style) { own } else { over.map_or(own, |b| if c.style.fg == Tint::FgDim { b.muted } else { b.ink }) };
            self.glyph(c.ch, c.style.bold, edge(col) as f32, ink, px, width, (0, height));
        }
    }

    fn paint_shapes(
        &mut self,
        b: &Boxed,
        roles: &Roles,
        px: &mut [u8],
        width: u32,
        height: u32,
        row_height: u32,
        frame: &Frame,
        scale: i32,
    ) {
        let e = scale.max(1) as u32;
        let clip = ((frame.side, width.saturating_sub(frame.side)), (frame.top, height.saturating_sub(frame.bottom)));
        for sh in &b.shapes {
            let (col, cols) = (usize::from(sh.col), usize::from(shape_columns(sh)));
            let x = (frame.side.saturating_add(self.edge(col)), frame.side.saturating_add(self.edge(col + cols)));
            let y = (
                row_y(frame.top, sh.row, sh.nudge.0, row_height),
                row_y(frame.top, sh.row.saturating_add(usize::from(sh.rows)), sh.nudge.1, row_height),
            );
            let inset = CHIP_INSET * e;
            let fill = shape_fill(roles, roles.popup_bg, sh.kind);
            // A tile's ring and an off track take `fg_dim` over whatever they lie on (the list,
            // the selected row's band, a card), read from the pixels already painted, so each
            // stands out of all of them.
            let under = |px: &[u8], x: u32, y: u32| pixel(px, width, x, y).unwrap_or(roles.popup_bg);
            match sh.kind {
                ShapeKind::Card => self.rounded(px, width, height, x, y, clip, fill, CARD_RADIUS, scale),
                ShapeKind::Band => self.rounded(px, width, height, x, y, clip, fill, BAND_RADIUS, scale),
                ShapeKind::Chip(_) => {
                    let y = (y.0.saturating_add(inset), y.1.saturating_sub(inset));
                    self.rounded(px, width, height, x, y, clip, fill, CHIP_RADIUS, scale);
                }
                ShapeKind::Tile => {
                    // A ring one logical px wide, then the fill inside it, rounded onto the ring.
                    let y = (y.0.saturating_add(inset), y.1.saturating_sub(inset));
                    let ring = mix(roles.fg_dim, under(px, x.0, y.0.midpoint(y.1)), TILE_RING_ALPHA);
                    self.rounded(px, width, height, x, y, clip, ring, CHIP_RADIUS, scale);
                    let inner = ((x.0.saturating_add(e), x.1.saturating_sub(e)), (y.0.saturating_add(e), y.1.saturating_sub(e)));
                    self.rounded(px, width, height, inner.0, inner.1, clip, fill, CHIP_RADIUS - 1, scale);
                }
                ShapeKind::Switch(on) => {
                    // A capsule five eighths as tall as it is wide (at most its rows less the
                    // insets), centred on its rows; the knob a disc one logical px inside it.
                    let w = x.1.saturating_sub(x.0);
                    let h = y.1.saturating_sub(y.0).saturating_sub(2 * inset).min(w.saturating_mul(5) / 8);
                    let top = y.0.saturating_add((y.1.saturating_sub(y.0) - h) / 2);
                    // Off, `fg_dim` over whatever the track lies on (the list, the selected row's
                    // band, a card), so it stands out of each.
                    let fill = if on { fill } else { mix(roles.fg_dim, under(px, x.0, top), OFF_TRACK_ALPHA) };
                    self.rounded(px, width, height, x, (top, top.saturating_add(h)), clip, fill, h / (2 * e), scale);
                    let d = h.saturating_sub(2 * e);
                    let left = if on { x.1.saturating_sub(e + d) } else { x.0.saturating_add(e) };
                    let knob = (left, left.saturating_add(d));
                    let y = (top.saturating_add(e), top.saturating_add(e + d));
                    self.rounded(px, width, height, knob, y, clip, roles.fg, d / (2 * e), scale);
                }
            }
            if let Some((ch, fallback, tint)) = sh.glyph {
                let ink = color(roles, fill, tint);
                // A character no loaded face draws inks nothing: its fallback takes its place.
                if !self.centred_glyph(ch, x, y, ink, px, width, height) {
                    self.centred_glyph(fallback, x, y, ink, px, width, height);
                }
            }
        }
    }

    fn centred_glyph(&mut self, ch: char, x: (u32, u32), y: (u32, u32), ink: Rgb, px: &mut [u8], width: u32, height: u32) -> bool {
        if self.cache.image_cache.len() >= MAX_CACHE {
            self.cache.image_cache.clear();
            self.cache.outline_command_cache.clear();
        }
        let Rgb(r, g, b) = ink;
        let base = Color::rgb(r, g, b);
        // Room inside the ring (one px) and a px more on each side, and the chip's inset.
        let e = self.scale.max(1) as u32;
        let room = (x.1.saturating_sub(x.0).saturating_sub(4 * e), y.1.saturating_sub(y.0).saturating_sub(2 * (CHIP_INSET + 2) * e));
        let fits = |(l, t, r, b): (i32, i32, i32, i32)| i64::from(r - l) < i64::from(room.0) && i64::from(b - t) < i64::from(room.1);
        let zoomed = self.shaped_at(ch, false, true);
        let (shaped, (left, top, right, bottom)) = match self.ink_bounds(&zoomed, base) {
            None => return false,
            Some(bounds) if fits(bounds) => (zoomed, bounds),
            Some(_) => {
                let plain = self.shaped(ch, false);
                let Some(bounds) = self.ink_bounds(&plain, base) else { return false };
                (plain, bounds)
            }
        };
        // Twice the offset: the rectangle's centre less the ink's, both doubled to stay in integers.
        let span = |a: u32, b: u32| i64::from(a) + i64::from(b);
        let shift = |rect: i64, lo: i32, hi: i32| i32::try_from((rect - i64::from(lo) - i64::from(hi) - 1).div_euclid(2)).unwrap_or(0);
        let (ox, oy) = (shift(span(x.0, x.1), left, right), shift(span(y.0, y.1), top, bottom));
        for g in shaped.iter() {
            let tint = g.color_opt.unwrap_or(base);
            self.cache.with_pixels(&mut self.fs, g.cache_key, tint, |dx, dy, c| {
                blend(px, width, height, ox.saturating_add(g.dx + dx), oy.saturating_add(g.y + dy), c);
            });
        }
        true
    }

    fn rounded(
        &mut self,
        px: &mut [u8],
        width: u32,
        height: u32,
        x: (u32, u32),
        y: (u32, u32),
        clip: ((u32, u32), (u32, u32)),
        fill: Rgb,
        radius: u32,
        scale: i32,
    ) {
        let (x, y) = ((x.0.max(clip.0.0), x.1.min(clip.0.1)), (y.0.max(clip.1.0), y.1.min(clip.1.1)));
        if x.0 >= x.1 || y.0 >= y.1 {
            return;
        }
        let o = (y.0 as usize * width as usize + x.0 as usize) * 4;
        let Some(under) = px.get(o..o + 4).and_then(|p| <[u8; 4]>::try_from(p).ok()) else { return };
        rect(px, width, height, x, y, fill);
        // A shape too small for its radius takes a smaller one, as the bar's blocks do.
        let radius = blocks::fitted_radius(radius, x.1 - x.0, y.1 - y.0, scale);
        blocks::round_block(px, width, height, x, y, self.masks.get(radius, scale), under, None);
    }

    fn boxed_glyphs(&mut self, b: &Boxed, i: usize, row: &Grid, roles: &Roles, base: Rgb, px: &mut [u8], width: u32, height: u32, x0: u32) {
        for (col, c) in row.cells().iter().enumerate() {
            if c.ch == ' ' || c.ch == CONT {
                continue;
            }
            let on = b.shapes.iter().rev().find(|sh| covers(sh, i, col));
            let under = if c.style.bg != Tint::Bg {
                color(roles, base, c.style.bg)
            } else {
                on.map_or(base, |sh| shape_fill(roles, base, sh.kind))
            };
            // A glyph on a chip stays inside it: a full-height one (the search field's cursor)
            // would otherwise reach past its inset.
            let inset = CHIP_INSET * self.scale.max(1) as u32;
            let rows = match on {
                Some(sh) if matches!(sh.kind, ShapeKind::Chip(_)) => (
                    if i == sh.row { inset } else { 0 },
                    if i + 1 == sh.row + usize::from(sh.rows) { height.saturating_sub(inset) } else { height },
                ),
                _ => (0, height),
            };
            let x = x0 + self.edge(col);
            self.glyph(c.ch, c.style.bold, x as f32, color(roles, under, c.style.fg), px, width, rows);
        }
    }
}

#[cfg(test)]
mod tests;
