//! The split shapes' silhouettes: `float-islands`, `wings`, `tab`, the notch's side bands.
//!
//! These bars are drawn as `floating` is (one band on `bar_bg`, pills blocks inside it, the shadow
//! below), then cut into bands: the columns between the bands are made transparent, each band's
//! corners are rounded as its shape says, and the shadow follows each band's own silhouette.
//! `bands` says where the bands are, in cells, so that the painter and the opaque region agree.
//!
//! Never:
//! - draw on the gap between two bands: it stays transparent, and clicks there reach the bar (the
//!   input region is the bar's rows, whatever is painted);
//! - claim a corner, a gap or a shadow as opaque.
//!
//! See: docs/features/themes.md ("Bar styles").

use super::super::background::Background;
use super::blocks::{CLEAR, fill_px, fitted_radius, opaque, round_corners};
use super::floating::{FLOAT_RADIUS, pills_blocks, shadow};
use crate::layout::grid::group::Group;
use crate::layout::grid::group_kind::GroupKind;
use crate::paint::rect::Rect;
use alpheus_common::theme::roles::Roles;
use alpheus_common::theme::settings::style::shape::Shape;
use alpheus_paint::masks::mask_cache::MaskCache;

/// One band of a split shape: the cells it spans (None: to the screen's edge), which corners are
/// rounded (top left, top right, bottom left, bottom right), and whether it also reaches up to the
/// surface's top, above the others' rows (the notch's tab).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Band {
    pub start: Option<u16>,
    pub end: Option<u16>,
    pub round: [bool; 4],
    pub lift: bool,
}

impl Band {
    /// The band's physical x span in a surface `width` wide, `edge` giving a cell's left edge.
    pub(crate) fn span(&self, edge: impl Fn(u16) -> u32, width: u32) -> (u32, u32) {
        (self.start.map_or(0, &edge).min(width), self.end.map_or(width, &edge).min(width))
    }
}

/// The bands of `shape` over `groups`, from left to right: the left side, the notch's tab, the
/// right side; the right-hand side starts at `split`. No group at all: no band, nothing is drawn.
/// A side without a group has no band.
/// - `float-islands`: each side from its first block's start to its last block's end, rounded all
///   round;
/// - `wings`: each side reaches the screen's edge, square there and at the top, its inner bottom
///   corner rounded;
/// - `tab`: one band over the whole surface, its top corners square, its bottom ones rounded;
/// - `notch`: `float-islands`' two sides, and, when the layout centred the clock (`centred`), the
///   clock's block as a tab: square on top, rounded below, from the surface's top. Otherwise the
///   clock is a block of its side.
pub(crate) fn bands(shape: Shape, groups: &[Group], split: u16, centred: bool) -> [Option<Band>; 3] {
    if groups.is_empty() {
        return [None; 3];
    }
    if shape == Shape::Tab {
        return [Some(Band { start: None, end: None, round: [false, false, true, true], lift: false }), None, None];
    }
    let wings = shape == Shape::Wings;
    let tab = groups.iter().find(|g| shape == Shape::Notch && centred && g.kind == GroupKind::Clock);
    let side = || groups.iter().filter(|g| tab.is_none_or(|t| g.start != t.start));
    let first = side().next();
    let left = side().take_while(|g| g.start < split).last();
    let right = side().find(|g| g.start >= split);
    [
        left.zip(first).map(|(l, f)| Band {
            start: if wings { None } else { Some(f.start) },
            end: Some(l.end),
            round: if wings { [false, false, false, true] } else { [true; 4] },
            lift: false,
        }),
        tab.map(|t| Band { start: Some(t.start), end: Some(t.end), round: [false, false, true, true], lift: true }),
        right.zip(side().next_back()).map(|(r, l)| Band {
            start: Some(r.start),
            end: if wings { None } else { Some(l.end) },
            round: if wings { [false, false, true, false] } else { [true; 4] },
            lift: false,
        }),
    ]
}

/// Edges pass of the split shapes, over the cell backgrounds and under the glyphs, over the whole
/// surface (`height` = band + shadow): the pills blocks rounded, the gaps between bands cleared,
/// each band's corners rounded, then each band's shadow.
#[expect(clippy::too_many_arguments, reason = "a painter's call: the pixel buffer, its size and what is drawn")]
pub(crate) fn edges(
    masks: &mut MaskCache,
    px: &mut [u8],
    (width, height, band): (u32, u32, u32),
    scale: i32,
    advance: f32,
    roles: &Roles,
    bg: &Background,
    bands: &[Option<Band>; 3],
) {
    pills_blocks(masks, px, width, band, scale, advance, roles, bg);
    let edge = |col: u16| crate::paint::background::cell_edge(col, advance);
    // Between the bands, and beyond them, transparent; and nothing under the band but the shadow.
    let mut at = 0;
    for b in bands.iter().flatten() {
        let (x0, x1) = b.span(edge, width);
        fill_px(px, width, height, (at, x0.max(at)), (0, band), CLEAR);
        at = x1.max(at);
    }
    fill_px(px, width, height, (at, width), (0, band), CLEAR);
    fill_px(px, width, height, (0, width), (band, height), CLEAR);
    let peak = super::super::surfaces::shadow_peak(bg.style.parts().surface);
    for b in bands.iter().flatten() {
        let span = b.span(edge, width);
        let mask = masks.get(fitted_radius(FLOAT_RADIUS, span.1.saturating_sub(span.0), band, scale), scale);
        round_corners(px, width, band, span, (0, band), mask, CLEAR, None, b.round);
        shadow(px, width, height, band, span, mask, [b.round[2], b.round[3]], peak);
    }
}

/// The opaque claim of a band: its rows [`top`, `top` + `rows`) and logical columns [`x0`, `x1`)
/// without its rounded corners (`r` logical px, already fitted to the band: `fitted_radius`), as at
/// most three rectangles.
pub(crate) fn rects(x: (i32, i32), top: i32, rows: i32, r: i32, round: [bool; 4], out: &mut Vec<Rect>) {
    let (x0, x1) = x;
    let (tl, tr, bl, br) = (round[0], round[1], round[2], round[3]);
    let pick = |on: bool| if on { r } else { 0 };
    let mut push = |x0: i32, x1: i32, y0: i32, y1: i32| {
        if x1 > x0 && y1 > y0 {
            out.push(Rect { x: x0, y: y0, width: x1 - x0, height: y1 - y0 });
        }
    };
    push(x0 + pick(tl), x1 - pick(tr), top, top + r);
    push(x0, x1, top + r, top + rows - r);
    push(x0 + pick(bl), x1 - pick(br), top + rows - r, top + rows);
}

/// The rows above the band, `above` (surface rows [0, lead)), under a band that reaches up to the
/// surface's top: opaque `bar_bg` over its span, as the band itself. The notch's tab.
pub(crate) fn lift(above: &mut [u8], width: u32, bands: &[Option<Band>; 3], edge: impl Fn(u16) -> u32, roles: &Roles) {
    let lead = (above.len() / 4).checked_div(width as usize).unwrap_or(0) as u32;
    for b in bands.iter().flatten().filter(|b| b.lift) {
        fill_px(above, width, lead, b.span(&edge, width), (0, lead), opaque(roles.bar_bg));
    }
}
