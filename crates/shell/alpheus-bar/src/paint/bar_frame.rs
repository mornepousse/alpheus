//! `BarFrame`, a bar's last frame, kept so that the next one draws only the columns that changed.
//!
//! The Wayland buffers rotate, so the pixels live here, one copy per bar surface (width × height
//! × 4 bytes). A frame in columns runs every background pass over the whole buffer, draws the
//! glyphs near the changed columns only, then takes every other column back from this copy: the
//! same pixels as a whole repaint, without blending the other glyphs.
//!
//! It repaints whole when nothing is kept (`forget`), when the fonts, size, scale, colours, style
//! or hovered block differ, and, under every style but `flat`, when a block moved, grew or changed
//! hue (its shapes reach past the cells that changed).
//!
//! Never:
//! - keep a column whose pixels the change could reach: a span is widened by the furthest any
//!   glyph of the frame inks past its cell, and under `chips` to its whole block.

use super::background::{Background, cell_edge};
use super::painter::BarPaint;
use super::spans::Spans;
use crate::layout::grid::Grid;
use crate::layout::grid::cell::{CONT, Cell};
use crate::layout::grid::gauge::Gauge;
use crate::layout::grid::group::Group;
use crate::layout::placement::band_inset;
use alpheus_common::theme::roles::Roles;
use alpheus_common::theme::settings::module_colors::ModuleColors;
use alpheus_common::theme::settings::style::BarStyle;
use alpheus_common::theme::settings::style::decoration::Decoration;
use alpheus_paint::fonts::Fonts;

/// Past this many cells of overhang the frame is repainted whole.
const MAX_OVERHANG: u16 = 8;

/// Everything besides the grid that a frame's pixels depend on.
#[derive(Clone, Copy, PartialEq)]
struct Key {
    width: u32,
    height: u32,
    scale: i32,
    /// The `Fonts` that drew: others, at the same advance, draw other pixels.
    fonts: u64,
    advance: f32,
    roles: Roles,
    style: BarStyle,
    opacity: f32,
    module_colors: ModuleColors,
    hovered: Option<u16>,
}

/// A bar's last frame: empty until the first `paint`.
#[derive(Default)]
pub struct BarFrame {
    pixels: Vec<u8>,
    key: Option<Key>,
    /// The kept pixels' grid: its cells, its blocks, its gauges and their layout.
    cells: Vec<Cell>,
    groups: Vec<Group>,
    gauges: Vec<Gauge>,
    split: u16,
    centred: bool,
    nudge: i16,
    /// The most cells any glyph drawn into the frame inks past its own.
    overhang: u16,
    /// Whether the last `paint` repainted whole, and if not, the px spans it changed.
    whole: bool,
    damaged: Vec<(u32, u32)>,
}

impl BarFrame {
    /// The next `paint` repaints whole.
    pub fn forget(&mut self) {
        self.key = None;
    }

    /// What the last `paint` changed of the frame before it, as `(x, width)` px spans of the whole
    /// height, left to right; `None` when it repainted whole.
    pub fn repainted(&self) -> Option<&[(u32, u32)]> {
        (!self.whole).then_some(&self.damaged)
    }

    /// `grid` into `px`, a buffer of any earlier content, as `paint_bar` would paint it. True when
    /// only the changed columns were drawn.
    pub fn paint(
        &mut self,
        fonts: &mut Fonts,
        grid: &Grid,
        roles: &Roles,
        bg: &Background,
        px: &mut [u8],
        (width, height, scale): (u32, u32, i32),
    ) -> bool {
        let len = width as usize * height as usize * 4;
        self.damaged.clear();
        let Some(px) = px.get_mut(..len) else {
            self.whole = true;
            self.forget();
            return false;
        };
        let &Background { style, opacity, module_colors, hovered, .. } = bg;
        fonts.set_scale(scale);
        let advance = fonts.advance;
        let key = Key { width, height, scale, fonts: fonts.generation(), advance, roles: *roles, style, opacity, module_colors, hovered };
        let spans = if self.key == Some(key) && self.same_layout(grid, style) { self.changed(fonts, grid, style) } else { None };
        self.whole = spans.is_none();
        if let Some(spans) = &spans {
            self.paint_columns(fonts, grid, bg, px, &key, spans);
        } else {
            fonts.paint_bar(grid, roles, bg, px, (width, height, scale));
            self.overhang = grid.cells().iter().map(|c| overhang(fonts, c)).max().unwrap_or(0);
            self.pixels.clear();
            self.pixels.shrink_to(len);
            self.pixels.extend_from_slice(px);
        }
        self.key = Some(key);
        self.keep(grid);
        spans.is_some()
    }

    /// Whether `grid`'s blocks are laid out as the kept frame's. `flat` draws none.
    fn same_layout(&self, grid: &Grid, style: BarStyle) -> bool {
        self.cells.len() == grid.cells().len()
            && self.nudge == grid.nudge()
            && self.gauges == grid.gauges()
            && (style == BarStyle::Flat || (self.groups == grid.groups() && self.split == grid.split() && self.centred == grid.centred()))
    }

    fn keep(&mut self, grid: &Grid) {
        self.cells.clear();
        self.cells.extend_from_slice(grid.cells());
        self.groups.clear();
        self.groups.extend_from_slice(grid.groups());
        self.gauges.clear();
        self.gauges.extend_from_slice(grid.gauges());
        (self.split, self.centred, self.nudge) = (grid.split(), grid.centred(), grid.nudge());
    }

    /// The columns of `grid` to draw again, `None` when a glyph reaches too far to tell.
    fn changed(&mut self, fonts: &mut Fonts, grid: &Grid, style: BarStyle) -> Option<Spans> {
        let cells = self.cells.iter().zip(grid.cells());
        for (_, new) in cells.clone().filter(|(old, new)| old != new) {
            self.overhang = self.overhang.max(overhang(fonts, new));
        }
        if self.overhang > MAX_OVERHANG {
            return None;
        }
        let (columns, reach) = (grid.width(), self.overhang.max(1));
        // A chip's square ends at its first inked cell: what it covers moves with any of them.
        let chips = style.parts().decoration == Decoration::Chips;
        let mut spans = Spans::default();
        for (col, (old, new)) in (0u16..).zip(cells) {
            if old == new {
                continue;
            }
            spans.add(col.saturating_sub(reach), col.saturating_add(reach + 1), columns);
            if chips && let Some(g) = grid.groups().iter().find(|g| g.start <= col && col < g.end) {
                spans.add(g.start, g.end, columns);
            }
        }
        Some(spans)
    }

    /// The `spans` of `grid` over the kept pixels, then the whole frame into `px`.
    fn paint_columns(&mut self, fonts: &mut Fonts, grid: &Grid, bg: &Background, px: &mut [u8], key: &Key, spans: &Spans) {
        if spans.as_slice().is_empty() {
            px.copy_from_slice(&self.pixels);
            return;
        }
        let columns = grid.width();
        let skipped = spans.skipped(self.overhang.max(1), columns);
        fonts.paint_bar_skipping(grid, &key.roles, bg, px, (key.width, key.height, key.scale), skipped.as_slice());
        let inset = band_inset(key.style) * key.scale.max(1) as u32;
        // The first and last columns take what lies beyond the cells with them.
        let left = |col: u16| if col == 0 { 0 } else { (inset + cell_edge(col, key.advance)).min(key.width) };
        let right = |col: u16| if col >= columns { key.width } else { left(col) };
        self.damaged.extend(spans.as_slice().iter().map(|&(start, end)| (left(start), right(end) - left(start))));
        let row = key.width as usize * 4;
        for (new, kept) in px.chunks_exact_mut(row).zip(self.pixels.chunks_exact_mut(row)) {
            let mut at = 0;
            for &(x, width) in &self.damaged {
                let (x0, x1) = (x as usize * 4, (x + width) as usize * 4);
                new[at..x0].copy_from_slice(&kept[at..x0]);
                kept[x0..x1].copy_from_slice(&new[x0..x1]);
                at = x1;
            }
            new[at..].copy_from_slice(&kept[at..]);
        }
    }
}

/// How far `c`'s glyph inks past its cell.
fn overhang(fonts: &mut Fonts, c: &Cell) -> u16 {
    if c.ch == ' ' || c.ch == CONT { 0 } else { fonts.overhang(c.ch, c.style.bold) }
}
