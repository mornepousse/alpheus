//! The block styles' passes, `islands` and `pills`, and the shared pixel helpers.
//!
//! In detail (docs/features/themes.md): `islands` (the bar
//! transparent, each group a rounded `pill_bg` block with a 1 px border,
//! inset 2 px from the bar's top and bottom), the `pills` fill and its text colour, and the
//! premultiplied pixel helpers the powerline and floating passes share. Every pixel written here
//! is premultiplied ARGB8888 (wl_shm: B, G, R, A).

use super::super::background::Background;
use crate::layout::grid::group::Group;
use crate::layout::grid::tint::Tint;
use crate::paint::background::cell_edge;
use alpheus_common::theme::contrast::ratio;
use alpheus_common::theme::rgb::Rgb;
use alpheus_common::theme::roles::Roles;
use alpheus_common::theme::settings::module_colors::ModuleColors;
use alpheus_common::theme::settings::style::BarStyle;
use alpheus_common::theme::settings::style::decoration::Decoration;
use alpheus_common::theme::settings::style::shape::Shape;
use alpheus_config::bar::module_id::ModuleId;
use alpheus_paint::masks::mask_cache::MaskCache;
use alpheus_paint::pixels::premultiplied;
use alpheus_surface::paint::color::color;
pub(crate) use alpheus_surface::paint::{
    on_block::{OnBlock, in_state},
    round::{CLEAR, Px, fitted_radius, over, round_block, round_corners},
};

/// The inks `pill_inks` keeps, on the stack: one per block. A block holds at least one module and
/// bar.toml rejects a duplicate module, so a bar never has more blocks than modules.
pub(crate) const MAX_BLOCKS: usize = ModuleId::ALL.len();
/// Icons the text pass may restyle (dots hide every icon of a group; a group holds a handful).
pub(crate) const MAX_INKS: usize = 4 * MAX_BLOCKS;

/// Logical px cap of an island's corner radius.
const ISLAND_RADIUS_CAP: u32 = 8;

/// Logical px between an island block and the bar's top and bottom edges (the
/// mockup): with the radius formula, a block on the default 22 px bar is a pill.
pub(crate) const ISLAND_INSET: u32 = 2;

/// The plain fill (`background::fill_rect`), under the name the block passes use.
pub(crate) use alpheus_paint::pixels::fill_rect as fill_px;

pub(crate) fn opaque(c: Rgb) -> Px {
    premultiplied(c, 0xff)
}

/// An island's corner radius, logical px, for a bar `bar_height` logical px tall.
pub(crate) fn island_radius(bar_height: u32) -> u32 {
    (bar_height / 2).saturating_sub(2).min(ISLAND_RADIUS_CAP)
}

/// An island block's physical rows [top, bottom) in a band `height` physical px tall at `scale`:
/// `ISLAND_INSET` logical px off each edge, never past the middle.
pub(crate) fn island_y(height: u32, scale: i32) -> (u32, u32) {
    let top = ISLAND_INSET.saturating_mul(scale.max(1) as u32).min(height / 2);
    (top, height - top)
}

/// A group's physical x span: its cells' edges, rounded as `paint_cells` rounds them.
pub(crate) fn block_x(g: &Group, advance: f32) -> (u32, u32) {
    (cell_edge(g.start, advance), cell_edge(g.end, advance))
}

/// Whether `pills` applies: only under the styles that draw blocks (islands, the two bands,
/// capsules, wells, chips, brackets, arrows) and floating, which always did. Elsewhere
/// the layout gives it `full`'s look, and the painter does nothing more.
pub(crate) fn pills(bg: &Background) -> bool {
    let parts = bg.style.parts();
    let blocks = matches!(parts.shape, Shape::Islands | Shape::TwoBands)
        || matches!(
            parts.decoration,
            Decoration::Capsules | Decoration::Wells | Decoration::Chips | Decoration::Brackets | Decoration::Arrows
        );
    let always = bg.style == BarStyle::Floating;
    bg.module_colors == ModuleColors::Pills && (blocks || always)
}

/// Whether the style is `powerline-round`, whose blocks are always in their hue.
pub(crate) fn round_caps(bg: &Background) -> bool {
    bg.style.parts().decoration == Decoration::RoundCaps
}

/// A `powerline-round` block's fill: its hue whatever `module_colors` says, `otherwise` (the
/// alternating `pill_bg` / `raised` of `powerline::base`) for a block with none.
pub(crate) fn round_fill(roles: &Roles, g: &Group, otherwise: Rgb) -> Rgb {
    g.hue.map_or(otherwise, |h| color(roles, roles.bar_bg, Tint::Hue(h)))
}

/// A block's fill: its first module's hue under pills, `otherwise` (the style's own) else.
pub(crate) fn block_fill(roles: &Roles, bg: &Background, g: &Group, otherwise: Rgb) -> Rgb {
    if round_caps(bg) {
        return round_fill(roles, g, otherwise);
    }
    match g.hue {
        Some(h) if pills(bg) => color(roles, roles.bar_bg, Tint::Hue(h)),
        _ => otherwise,
    }
}

/// The text on a pill of `fill`: whichever of `bar_bg` and `fg` contrasts more with it (WCAG 2
/// ratio); `bar_bg` on a tie.
pub(crate) fn on_fill(roles: &Roles, fill: Rgb) -> Rgb {
    if ratio(roles.bar_bg, fill) >= ratio(roles.fg, fill) { roles.bar_bg } else { roles.fg }
}

/// A muted cell's ink on a pill (2026-10-08): the pill's `ink` mixed 50 % toward its `fill`,
/// paler than normal text, as `fg_dim` is beside `fg` on the bar.
pub(crate) fn muted_on_fill(ink: Rgb, fill: Rgb) -> Rgb {
    let half = |a: u8, b: u8| (u16::from(a) + u16::from(b)).div_ceil(2) as u8;
    Rgb(half(ink.0, fill.0), half(ink.1, fill.1), half(ink.2, fill.2))
}

/// The pills ink of every hued block, on the stack (no allocation per frame); none when pills does
/// not apply, so the text pass is then exactly today's.
pub(crate) fn pill_inks(roles: &Roles, bg: &Background) -> ([OnBlock; MAX_INKS], usize) {
    let mut on = [OnBlock { start: 0, end: 0, ink: roles.fg, muted: roles.fg_dim, hidden: false }; MAX_INKS];
    let mut n = 0;
    if pills(bg) || round_caps(bg) {
        for g in bg.groups {
            // Hued blocks only: a hueless round block is `pill_bg` or `raised`, with the normal ink.
            let Some(h) = g.hue else { continue };
            let fill = color(roles, roles.bar_bg, Tint::Hue(h));
            if n == MAX_BLOCKS {
                break;
            }
            let ink = on_fill(roles, fill);
            on[n] = OnBlock { start: g.start, end: g.end, ink, muted: muted_on_fill(ink, fill), hidden: false };
            n += 1;
        }
    }
    (on, n)
}

/// Background pass of the split shapes (`outside` = `CLEAR`):
/// - the whole band `outside`;
/// - each group a plain block in `pill_bg`, or its hue under pills, in the rows `island_y` gives
///   (inset 2 logical px top and bottom).
///
/// The cell backgrounds then go in those rows only, and `round_islands` rounds and
/// borders the blocks before the glyphs.
#[expect(clippy::too_many_arguments, reason = "a painter's call: the pixel buffer, its size and what is drawn")]
pub(crate) fn background(px: &mut [u8], width: u32, height: u32, scale: i32, advance: f32, roles: &Roles, bg: &Background, outside: Px) {
    fill_px(px, width, height, (0, width), (0, height), outside);
    let rows = island_y(height, scale);
    for g in bg.groups {
        fill_px(px, width, height, block_x(g, advance), rows, opaque(block_fill(roles, bg, g, roles.pill_bg)));
    }
}

/// Edges pass of the block shapes (islands, the two bands, ...), over the cell backgrounds and under the glyphs (no
/// glyph pixel is ever erased): each block's corners rounded to the island radius
/// (cached mask per radius and scale), and a 1 logical px border in `border_over` its fill.
#[expect(clippy::too_many_arguments, reason = "a painter's call: the pixel buffer, its size and what is drawn")]
pub(crate) fn round_islands(
    masks: &mut MaskCache,
    px: &mut [u8],
    width: u32,
    height: u32,
    scale: i32,
    advance: f32,
    roles: &Roles,
    bg: &Background,
    outside: Px,
) {
    let e = scale.max(1) as u32;
    let radius = island_radius(height / e);
    let (top, bottom) = island_y(height, scale);
    for g in bg.groups {
        let x = block_x(g, advance);
        let fill = block_fill(roles, bg, g, roles.pill_bg);
        let mask = masks.get(fitted_radius(radius, x.1.saturating_sub(x.0), bottom - top, scale), scale);
        round_block(px, width, height, x, (top, bottom), mask, outside, Some((opaque(roles.border_over(fill)), e)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::modules::row::ModuleRow as _;

    /// Every hued block gets its ink, even with each hued module in a block of its own (the most a
    /// bar can have: bar.toml rejects duplicates): none is left in `fg` on its hue.
    #[test]
    fn every_hued_block_gets_its_pills_ink() {
        use crate::layout::grid::group_kind::GroupKind;
        let roles = Roles::default();
        let groups: Vec<Group> = (0u16..)
            .zip(ModuleId::ALL.iter().filter_map(|&m| m.spec().hue))
            .map(|(i, hue)| Group { kind: GroupKind::Status, start: 2 * i, end: 2 * i + 1, hue: Some(hue) })
            .collect();
        assert!(groups.len() >= 6, "the hued modules: {}", groups.len());
        let bg = Background { style: BarStyle::Islands, opacity: 0.8, module_colors: ModuleColors::Pills, groups: &groups, hovered: None };
        let (on, n) = pill_inks(&roles, &bg);
        assert_eq!(n, groups.len(), "one ink per hued block");
        assert_eq!(on[n - 1].start, groups[n - 1].start, "the last one included");
    }

    /// Half the bar height minus 2 px, capped at 8.
    #[test]
    fn island_radius_is_half_the_height_minus_2_capped_at_8() {
        assert_eq!(island_radius(22), 8, "the default bar: 9 capped to 8");
        assert_eq!(island_radius(16), 6);
        assert_eq!(island_radius(3), 0);
        assert_eq!(island_radius(0), 0);
    }

    /// Island blocks are inset 2 logical px top and bottom; never past the middle.
    #[test]
    fn island_rows_are_inset_two_logical_px() {
        assert_eq!(island_y(22, 1), (2, 20));
        assert_eq!(island_y(44, 2), (4, 40));
        assert_eq!(island_y(3, 1), (1, 2), "a tiny bar: the inset shrinks, never crosses");
        assert_eq!(island_y(0, 1), (0, 0));
    }

    /// The text on a pill takes whichever of bar_bg and fg contrasts more with the hue.
    #[test]
    fn on_fill_takes_whichever_of_bar_bg_and_fg_contrasts_more() {
        let mut r = Roles { bar_bg: Rgb(0x10, 0x10, 0x10), fg: Rgb(0xf0, 0xf0, 0xf0), ..Roles::default() };
        assert_eq!(on_fill(&r, Rgb(0xf9, 0xe2, 0xaf)), r.bar_bg, "a light hue: the dark bar_bg");
        assert_eq!(on_fill(&r, Rgb(0x30, 0x30, 0x80)), r.fg, "a dark hue: the light fg");
        r.bar_bg = Rgb(0xee, 0xee, 0xee);
        r.fg = Rgb(0x20, 0x20, 0x20);
        assert_eq!(on_fill(&r, Rgb(0xf9, 0xe2, 0xaf)), r.fg, "a light theme: the same rule, the other way round");
    }
}
