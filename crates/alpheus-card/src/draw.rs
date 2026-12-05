//! The card's pixels: a `popup_bg` surface, the rows' text in the theme's roles, the frame.
//!
//! Never:
//! - paint with anything but the theme's roles, which the caller passes in.
//!
//! See: docs/superpowers/specs/2026-12-03-polkit-agent-design.md.

use alpheus_common::theme::Roles;
use alpheus_paint::fonts::Fonts;
use alpheus_paint::frame::draw_frame;
use alpheus_paint::overlay::box_size;
use alpheus_paint::pixels::fill;
use unicode_width::UnicodeWidthChar;

use crate::card::{COLUMNS, Span};
use crate::style::{ROW_HEIGHT, tone_style};

/// Logical px size of the card for `rows` rows at `scale`.
pub fn card_size(fonts: &mut Fonts, rows: usize, scale: i32) -> (u32, u32) {
    let advance = fonts.advance(scale);
    let frame = fonts.frame(scale);
    let row_height = ROW_HEIGHT * scale.max(1) as u32;
    box_size(COLUMNS, rows.min(usize::from(u16::MAX)) as u16, advance, row_height, scale, &frame)
}

/// Paints `rows` over the whole `w` × `h` physical buffer: the background, each row's spans from
/// the frame's inner edge, one column per unit of display width, then the frame.
#[allow(clippy::too_many_arguments)]
pub fn paint(fonts: &mut Fonts, roles: &Roles, rows: &[Vec<Span>], px: &mut [u8], w: u32, h: u32, scale: i32) {
    if px.len() < w as usize * h as usize * 4 {
        return;
    }
    let advance = fonts.advance(scale);
    let row_height = ROW_HEIGHT * scale.max(1) as u32;
    let cells = (COLUMNS, rows.len().min(usize::from(u16::MAX)) as u16);
    let frame = fonts.frame(scale).fitted(cells, advance, row_height, (w, h));
    let bg = roles.popup_bg;
    fill(px, w, 0, w, h, bg);
    let band = w as usize * row_height as usize * 4;
    for (i, row) in rows.iter().enumerate() {
        let start = (frame.top as usize + i * row_height as usize) * w as usize * 4;
        let Some(slice) = px.get_mut(start..start + band) else { break };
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
    draw_frame(px, w, h, &frame, roles.border_over(bg));
}

#[cfg(test)]
mod tests;
