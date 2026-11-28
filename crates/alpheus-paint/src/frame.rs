//! The pixel frame of a boxed surface: its measures and its drawn edge.
//!
//! `Frame` is what a boxed surface (popup, launcher, bubble, the control center) keeps between its
//! edge and its rows; `draw_frame` strokes it with anti-aliased rounded corners.

use crate::pixels::rect;
use alpheus_common::theme::Rgb;

/// Logical px between a boxed surface's edge and its rows' cells, on each side, before the
/// pad cell every row carries.
const FRAME_SIDE: u32 = 4;
/// Logical px radius of a boxed surface's rounded corners.
const FRAME_RADIUS: u32 = 6;
/// Logical px between a chip or a switch's track and the top and bottom of its rows.
pub const CHIP_INSET: u32 = 2;

/// Pixels between a row's edges and the ink of a capital letter in it: what `Frame::new`
/// measures the visible margin from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ink {
    /// Left of the cell to the first inked column.
    pub left: u32,
    /// Top of the row to the first inked line.
    pub top: u32,
    /// Last inked line to the bottom of the row.
    pub bottom: u32,
}

/// The colour of a boxed surface's frame: the border (popups, the launcher, a bubble), or `urgent`
/// for a critical notification's bubble. Separators and the divider always
/// keep the border.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameInk {
    Border,
    Urgent,
}

/// The pixel frame of a boxed surface (popups, the launcher), physical px: a `stroke` thick line
/// along the surface's edge with `radius` rounded corners, and the room between it and the
/// rows' cells. The room is not the same on every side: the visible gap between the stroke
/// and the text is, so the vertical insets make up for the leading a row carries above and
/// below its letters (`Ink`), and the sides count the pad cell each row starts and ends with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frame {
    /// Left and right.
    pub side: u32,
    pub top: u32,
    pub bottom: u32,
    pub stroke: u32,
    pub radius: u32,
}

impl Frame {
    /// At `scale`, for cells `advance` wide and the `ink` of the font's capitals in a row.
    pub fn new(scale: i32, advance: f32, ink: Ink) -> Frame {
        let e = scale.max(1) as u32;
        let (radius, pad) = (FRAME_RADIUS * e, advance.round().max(0.0) as u32);
        // Stroke to the first column's ink: the side room, the pad cell, the letter's own bearing.
        // A row with a lot of leading (a tall bar) would need a vertical inset below the corner
        // radius, so the gap grows to keep one, and the side inset grows with it: the visible
        // gaps stay equal on every side.
        let gap = (FRAME_SIDE * e + pad + ink.left).max(ink.top + radius).max(ink.bottom + radius);
        Frame { side: gap - pad - ink.left, top: gap - ink.top, bottom: gap - ink.bottom, stroke: e, radius }
    }

    /// The frame of a box whose outermost content is shapes (`Edge::Shapes`) at `scale`, for cells
    /// `advance` wide and the `ink` of the font's capitals: the visible gap of `new`'s frame kept,
    /// measured to the shapes' edges, past the pad cell at the sides and a chip's inset
    /// (`CHIP_INSET`) on the first and the last rows.
    pub fn around_shapes(scale: i32, advance: f32, ink: Ink) -> Frame {
        let text = Frame::new(scale, advance, ink);
        let (pad, inset) = (advance.round().max(0.0) as u32, CHIP_INSET * scale.max(1) as u32);
        let gap = text.side + pad + ink.left;
        Frame { side: gap - pad, top: gap - inset, bottom: gap - inset, ..text }
    }

    /// This frame inside a surface of `size` physical px holding `cells` columns × rows: the room
    /// the cells leave over (a compositor-imposed size, the logical rounding of a scale) shared
    /// evenly between the two sides, so the margins stay even.
    pub fn fitted(&self, cells: (u16, u16), advance: f32, row_height: u32, size: (u32, u32)) -> Frame {
        let width = (f32::from(cells.0) * advance).ceil() as u32 + 2 * self.side;
        let height = u32::from(cells.1) * row_height + self.top + self.bottom;
        let (extra_w, extra_h) = (size.0.saturating_sub(width), size.1.saturating_sub(height));
        Frame { side: self.side + extra_w / 2, top: self.top + extra_h / 2, bottom: self.bottom + extra_h - extra_h / 2, ..*self }
    }

    /// What the frame adds to the cells' width and height.
    pub fn extra(&self) -> (u32, u32) {
        (2 * self.side, self.top + self.bottom)
    }
}
/// Draws `frame` along the edge of the buffer: straight strokes, and in each corner a quarter
/// ring anti-aliased on both of its edges, the part beyond it left transparent (the buffer is
/// premultiplied ARGB8888) and the part inside it left as the rows painted it.
pub fn draw_frame(px: &mut [u8], width: u32, height: u32, frame: &Frame, ink: Rgb) {
    let Rgb(sr, sg, sb) = ink;
    let r = frame.radius.min(width / 2).min(height / 2);
    let s = frame.stroke.min(r.max(1));
    rect(px, width, height, (r, width.saturating_sub(r)), (0, s), ink);
    rect(px, width, height, (r, width.saturating_sub(r)), (height.saturating_sub(s), height), ink);
    rect(px, width, height, (0, s), (r, height.saturating_sub(r)), ink);
    rect(px, width, height, (width.saturating_sub(s), width), (r, height.saturating_sub(r)), ink);
    let (rf, sf) = (r as f32, s as f32);
    let mix = |stroke: u8, back: u8, ring: f32, inside: f32| {
        ((f32::from(stroke) * ring + f32::from(back) * inside).round()).clamp(0.0, 255.0) as u8
    };
    for cy in 0..r {
        for cx in 0..r {
            // Distance of the pixel's centre to the corner circle's centre, in the corner's own
            // axes (the top left one): coverage of the outer and of the inner edge.
            let d = ((rf - cx as f32 - 0.5).powi(2) + (rf - cy as f32 - 0.5).powi(2)).sqrt();
            let outer = (rf - d + 0.5).clamp(0.0, 1.0);
            let inner = (rf - sf - d + 0.5).clamp(0.0, 1.0);
            let ring = outer - inner;
            for (x, y) in [(cx, cy), (width - 1 - cx, cy), (cx, height - 1 - cy), (width - 1 - cx, height - 1 - cy)] {
                let o = (y as usize * width as usize + x as usize) * 4;
                if let Some(dst) = px.get_mut(o..o + 4) {
                    let (b, g, r) = (mix(sb, dst[0], ring, inner), mix(sg, dst[1], ring, inner), mix(sr, dst[2], ring, inner));
                    dst.copy_from_slice(&[b, g, r, (outer * 255.0).round() as u8]);
                }
            }
        }
    }
}
