//! The card's pixels: a `popup_bg` surface, the rows' text in the theme's roles, the frame.
//!
//! Never:
//! - paint with anything but the theme's roles, which the caller passes in.
//!
//! See: docs/features/polkit.md.

use alpheus_common::theme::rgb::Rgb;
use alpheus_common::theme::roles::Roles;
use alpheus_paint::border::frame::draw_frame;
use alpheus_paint::fonts::Fonts;
use alpheus_paint::overlay::cells::box_size;
use alpheus_paint::pixels::{fill, rect};
use unicode_width::UnicodeWidthChar;

use super::style::{ROW_HEIGHT, tone_style};
use crate::card::picture::{MIN_MODULE_PX, Picture, QUIET, module_px};
use crate::card::span::Span;
use crate::card::view::COLUMNS;

/// The picture's tile at `advance`: its module's side and its own side, physical px. The room is
/// the card's cells' width, or what three px modules need when that is less.
fn tile(advance: f32, size: u16) -> (u32, u32, u32) {
    let modules = u32::from(size) + 2 * u32::from(QUIET);
    let room = ((f32::from(COLUMNS) * advance).ceil() as u32).max(MIN_MODULE_PX * modules);
    let module = module_px(room, size);
    (room, module, module * modules)
}

/// Logical px size of the card for `rows` rows, and a picture of `picture` modules a side, at
/// `scale`. The tile adds its height; the width grows only when a module would be under 3 px.
pub fn card_size(fonts: &mut Fonts, rows: usize, picture: Option<u16>, scale: i32) -> (u32, u32) {
    let advance = fonts.advance(scale);
    let frame = fonts.frame(scale);
    let row_height = ROW_HEIGHT * scale.max(1) as u32;
    let (mut w, mut h) = box_size(COLUMNS, rows.min(usize::from(u16::MAX)) as u16, advance, row_height, scale, &frame);
    if let Some(size) = picture {
        let e = scale.max(1) as u32;
        let (room, _, side) = tile(advance, size);
        w = w.max((room + frame.extra().0).div_ceil(e));
        h += side.div_ceil(e);
    }
    (w, h)
}

/// Paints `rows` over the whole `w` × `h` physical buffer: the background, each row's spans from
/// the frame's inner edge, one column per unit of display width, then the frame. A `picture` and
/// the row it goes under is drawn black on white (a camera reads it, whatever the theme), centred,
/// and the rows below it move down by its height.
#[expect(clippy::too_many_arguments, reason = "a painter's call: the pixel buffer, its size and what is drawn")]
pub fn paint(
    fonts: &mut Fonts,
    roles: &Roles,
    rows: &[Vec<Span>],
    picture: Option<(&Picture, usize)>,
    px: &mut [u8],
    w: u32,
    h: u32,
    scale: i32,
) {
    if px.len() < w as usize * h as usize * 4 {
        return;
    }
    let advance = fonts.advance(scale);
    let row_height = ROW_HEIGHT * scale.max(1) as u32;
    let side = picture.map_or(0, |(p, _)| tile(advance, p.size()).2);
    let cells = (COLUMNS, rows.len().min(usize::from(u16::MAX)) as u16);
    let frame = fonts.frame(scale).fitted(cells, advance, row_height, (w, h.saturating_sub(side)));
    let bg = roles.popup_bg;
    fill(px, w, 0, w, h, bg);
    let band = w as usize * row_height as usize * 4;
    for (i, row) in rows.iter().enumerate() {
        let below = picture.is_some_and(|(_, at)| i > at);
        let top = frame.top as usize + i * row_height as usize + if below { side as usize } else { 0 };
        let Some(slice) = px.get_mut(top * w as usize * 4..top * w as usize * 4 + band) else { break };
        let mut col = 0;
        for span in row {
            let (ink, bold) = tone_style(span.tone, roles);
            for c in span.text.chars() {
                let width = c.width().unwrap_or(0);
                if width == 0 {
                    continue;
                }
                if c != ' ' {
                    fonts.glyph(c, bold, (frame.side + fonts.edge(col)) as f32, ink, slice, w, (0, row_height));
                }
                col += width;
            }
        }
    }
    if let Some((picture, at)) = picture {
        let y = frame.top + (at as u32 + 1) * row_height;
        draw_tile(px, (w, h), picture, advance, (w.saturating_sub(side) / 2, y));
    }
    draw_frame(px, w, h, &frame, roles.border_over(bg));
}

/// The picture at `origin`: the white tile with its quiet zone, then each run of dark modules of a
/// row as one filled rectangle.
fn draw_tile(px: &mut [u8], (w, h): (u32, u32), picture: &Picture, advance: f32, origin: (u32, u32)) {
    let (_, module, side) = tile(advance, picture.size());
    rect(px, w, h, (origin.0, origin.0 + side), (origin.1, origin.1 + side), Rgb(255, 255, 255));
    let quiet = u32::from(QUIET) * module;
    for y in 0..picture.size() {
        let mut x = 0;
        while x < picture.size() {
            if !picture.dark(x, y) {
                x += 1;
                continue;
            }
            let start = x;
            while x < picture.size() && picture.dark(x, y) {
                x += 1;
            }
            let (left, top) = (origin.0 + quiet + u32::from(start) * module, origin.1 + quiet + u32::from(y) * module);
            rect(px, w, h, (left, left + u32::from(x - start) * module), (top, top + module), Rgb(0, 0, 0));
        }
    }
}
