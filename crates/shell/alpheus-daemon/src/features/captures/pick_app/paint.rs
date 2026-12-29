//! The picker's overlay pixels: the lens, the swatch and the colour card laid over the frozen frame.

use super::{Area, BORDER, union};
use crate::features::captures::select_app::{fill_rect, lay_over};
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::{Grid, text_width};
use alpheus_bar::widgets::boxed;
use alpheus_captures::pick::lens::{LENS, ZOOM, lens_origin};
use alpheus_captures::pick::shot::Shot;
use alpheus_captures::pick::value::{DEFAULT_FORMAT, value_text};
use alpheus_captures::select::label::LABEL_GAP;
use alpheus_common::theme::rgb::Rgb;
use alpheus_common::theme::roles::Roles;
use alpheus_paint::border::frame_ink::FrameInk;
use alpheus_paint::fonts::Fonts;
use alpheus_paint::overlay::cells::box_size;
use alpheus_surface::paint::grid_paint::GridPaint;

/// What the overlay's card is drawn with: the fonts, the colours, the bar's height in pixels.
pub(super) struct PickInk<'a> {
    fonts: &'a mut Fonts,
    roles: &'a Roles,
    height: u32,
}

impl<'a> PickInk<'a> {
    pub(super) fn new(fonts: &'a mut Fonts, roles: &'a Roles, height: u32) -> Self {
        PickInk { fonts, roles, height }
    }
}

/// The lens painted into `px` (premultiplied ARGB, `width` × `height` physical px): `cells` (row by
/// row, `LENS` a side), each a square of `cell` px, its top left at (x0, y0), framed `border` px
/// outside in `accent`; the centre cell outlined in white or black, whichever stands out from it.
/// Returns the area it covers, frame included. A buffer too small for its size is left alone.
pub(crate) fn paint_lens(
    px: &mut [u8],
    width: u32,
    height: u32,
    (x0, y0, cell): (i32, i32, u32),
    cells: &[Rgb; LENS * LENS],
    border: u32,
    accent: Rgb,
) -> Area {
    let (c, b, side) = (cell as i32, border as i32, (cell as usize * LENS) as i32);
    let area = (x0 - b, y0 - b, x0 + side + b, y0 + side + b);
    if px.len() < width as usize * height as usize * 4 {
        return area;
    }
    fill_rect(px, width, height, area, ink(accent));
    for (i, colour) in cells.iter().enumerate() {
        let (cx, cy) = (x0 + (i % LENS) as i32 * c, y0 + (i / LENS) as i32 * c);
        fill_rect(px, width, height, (cx, cy, cx + c, cy + c), ink(*colour));
    }
    // The centre cell: an outline a tenth of the cell thick, at least 1 px, inside it.
    let centre = cells[LENS * LENS / 2];
    let mark = if luminance(centre) > 127 { [0, 0, 0, 255] } else { [255, 255, 255, 255] };
    let (cx, cy) = (x0 + (LENS / 2) as i32 * c, y0 + (LENS / 2) as i32 * c);
    let t = (c / 10).max(1);
    for strip in [(cx, cy, cx + c, cy + t), (cx, cy + c - t, cx + c, cy + c), (cx, cy, cx + t, cy + c), (cx + c - t, cy, cx + c, cy + c)] {
        fill_rect(px, width, height, strip, mark);
    }
    area
}

/// The swatch: a square of `colour`, (x, y, side) in physical px, framed `border` px outside in
/// `accent`. Returns the area it covers.
pub(crate) fn paint_swatch(
    px: &mut [u8],
    width: u32,
    height: u32,
    (x, y, side): (i32, i32, u32),
    colour: Rgb,
    border: u32,
    accent: Rgb,
) -> Area {
    let (s, b) = (side as i32, border as i32);
    let area = (x - b, y - b, x + s + b, y + s + b);
    fill_rect(px, width, height, area, ink(accent));
    fill_rect(px, width, height, (x, y, x + s, y + s), ink(colour));
    area
}

/// An opaque colour in the buffer's byte order.
fn ink(Rgb(r, g, b): Rgb) -> [u8; 4] {
    [b, g, r, 255]
}

/// The colour's brightness, 0 to 255 (Rec. 601 weights, in integers).
fn luminance(Rgb(r, g, b): Rgb) -> u32 {
    (299 * u32::from(r) + 587 * u32::from(g) + 114 * u32::from(b)) / 1000
}

/// Paints the lens, the swatch and the colour card at the pointer into `px` (`w` by `h` pixels at
/// scale `e`); the area they cover. `card` is the scratch the colour text is painted aside in.
pub(super) fn paint_pointer_overlay(
    px: &mut [u8],
    (w, h, e): (u32, u32, u32),
    (size, at, (px_x, px_y)): ((u32, u32), (f64, f64), (i32, i32)),
    (shot, card): (&Shot, &mut Vec<u8>),
    ink: PickInk,
) -> Option<Area> {
    let PickInk { fonts, roles, height } = ink;
    let colour = shot.colour_at(at);
    let cells = shot.lens(at);
    // The card: the launcher's frame and colours around the `#RRGGBB` text, painted aside.
    let text = value_text(colour, DEFAULT_FORMAT);
    let columns = text_width(&text) + 2;
    let mut grid = Grid::empty(text_width(&text));
    grid.write(0, text_width(&text), &text, Style::NORMAL);
    let boxed = boxed::padded(&[grid]);
    let scale = e as i32;
    let advance = fonts.advance(scale);
    let frame = fonts.frame(scale);
    let (lw, lh) = box_size(columns, 1, advance, height, scale, &frame);
    let (cw, ch) = (lw * e, lh * e);
    card.clear();
    card.resize(cw as usize * ch as usize * 4, 0);
    fonts.paint_boxed(&boxed, roles, card, cw, ch, height, scale, FrameInk::Border);
    // The block: the lens, and under it the swatch (as tall as the card) and the card.
    let lens = LENS as u32 * ZOOM;
    let gap = LABEL_GAP as u32;
    let block = (lens.max(lh + gap + lw), lens + gap + lh);
    let (ox, oy) = lens_origin((px_x, px_y), block, size);
    let (pe, ie) = (e as i32, (lens + gap) as i32);
    let lens_area = paint_lens(px, w, h, (ox * pe, oy * pe, ZOOM * e), &cells, BORDER * e, roles.accent);
    let swatch = paint_swatch(px, w, h, (ox * pe, (oy + ie) * pe, lh * e), colour, BORDER * e, roles.accent);
    let card_at = ((ox + (lh + gap) as i32) * pe, (oy + ie) * pe);
    lay_over(px, w, h, card, cw, ch, card_at);
    let card_area = (card_at.0, card_at.1, card_at.0 + cw as i32, card_at.1 + ch as i32);
    union(union(Some(lens_area), Some(swatch)), Some(card_area))
}
