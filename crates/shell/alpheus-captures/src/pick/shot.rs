//! The colour picker's model: the frame read under the pointer, the lens and the value's text.
//!
//! It also holds what the pointer and the keys make of a pick.
//!
//! Never: read a clock, a file or the Wayland connection, or log; read outside the frame; change its
//! answer once it has given `Picked` or `Cancelled`.
//! See: docs/features/captures.md

use crate::pick::lens::LENS;
use crate::pixels::frame::{Frame, pixel};
use crate::pixels::transform::{Transform, buffer_pixel, turned_a_quarter};
use alpheus_common::theme::rgb::Rgb;

/// The frame captured at open, and how the output shows it.
pub struct Shot {
    frame: Frame,
    transform: Transform,
    /// The output's size in shown pixels: the frame's, turned a quarter for a rotated output.
    shown: (u32, u32),
    /// Shown pixels per logical pixel.
    scale: f64,
}

impl Shot {
    /// The shot of an output of `logical_size` (None: the compositor gave no xdg-output, and the
    /// integer `scale_factor` stands in, below 1 read as 1), turned by `transform`.
    pub fn new(frame: Frame, logical_size: Option<(u32, u32)>, scale_factor: i32, transform: Transform) -> Shot {
        let shown = if turned_a_quarter(transform) { (frame.height, frame.width) } else { (frame.width, frame.height) };
        let scale = match logical_size {
            Some((w, _)) if w > 0 && shown.0 > 0 => f64::from(shown.0) / f64::from(w),
            _ => f64::from(scale_factor.max(1)),
        };
        Shot { frame, transform, shown, scale }
    }

    /// The colour of the shown pixel (x, y), clamped to the output; black past a frame too short.
    fn shown_pixel(&self, x: i64, y: i64) -> Rgb {
        let x = x.clamp(0, i64::from(self.shown.0.max(1)) - 1);
        let y = y.clamp(0, i64::from(self.shown.1.max(1)) - 1);
        let (bx, by) = buffer_pixel(self.transform, (x, y), self.shown);
        match pixel(&self.frame, bx, by) {
            Some([r, g, b, _]) => Rgb(r, g, b),
            None => Rgb(0, 0, 0),
        }
    }

    /// The shown pixel under a logical position.
    pub fn under(&self, (x, y): (f64, f64)) -> (i64, i64) {
        ((x * self.scale).floor() as i64, (y * self.scale).floor() as i64)
    }

    /// The colour under the logical position `at`, clamped to the output.
    pub fn colour_at(&self, at: (f64, f64)) -> Rgb {
        let (x, y) = self.under(at);
        self.shown_pixel(x, y)
    }

    /// The 9 × 9 pixels around the logical position `at`, row by row, the pointer's at the centre;
    /// past an edge, the edge's pixels repeat.
    pub fn lens(&self, at: (f64, f64)) -> [Rgb; LENS * LENS] {
        let (x, y) = self.under(at);
        let half = (LENS / 2) as i64;
        let mut cells = [Rgb(0, 0, 0); LENS * LENS];
        for (i, cell) in cells.iter_mut().enumerate() {
            let (col, row) = ((i % LENS) as i64, (i / LENS) as i64);
            *cell = self.shown_pixel(x + col - half, y + row - half);
        }
        cells
    }

    /// The frozen frame painted into `px`, a premultiplied ARGB buffer of `width` × `height` px for a
    /// surface drawn at buffer scale `buffer_scale`, over the region (x0, y0, x1, y1) of the buffer
    /// (clipped to it). Opaque: bytes B, G, R, 255. A buffer too small for its size is left alone.
    pub fn paint(&self, px: &mut [u8], width: u32, height: u32, buffer_scale: u32, region: (i32, i32, i32, i32)) {
        if px.len() < width as usize * height as usize * 4 {
            return;
        }
        let (x0, x1) = (region.0.clamp(0, width as i32), region.2.clamp(0, width as i32));
        let (y0, y1) = (region.1.clamp(0, height as i32), region.3.clamp(0, height as i32));
        // A buffer pixel's centre, in shown pixels: the same pixel for an integer scale, the nearest
        // for a fractional one.
        let ratio = self.scale / f64::from(buffer_scale.max(1));
        let shown = |p: i32| ((f64::from(p) + 0.5) * ratio).floor() as i64;
        for row in y0..y1 {
            let sy = shown(row);
            let start = (row as usize * width as usize + x0 as usize) * 4;
            let end = start + (x1 - x0).max(0) as usize * 4;
            let Some(line) = px.get_mut(start..end) else { return };
            for (k, out) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let Rgb(r, g, b) = self.shown_pixel(shown(x0 + k as i32), sy);
                *out = [b, g, r, 255];
            }
        }
    }
}
