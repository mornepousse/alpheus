//! What the picker's tests share: a frame whose pixels say where they are, and a colour.

use crate::pixels::format::Format;
use crate::pixels::frame::Frame;
use alpheus_common::theme::rgb::Rgb;

/// A `width` × `height` XRGB frame whose pixel (x, y) is (x, y, 7) as R, G, B.
pub(super) fn ramp(width: u32, height: u32) -> Frame {
    let mut data = Vec::new();
    for y in 0..height {
        for x in 0..width {
            data.extend_from_slice(&[7, y as u8, x as u8, 0]);
        }
    }
    Frame { width, height, stride: width * 4, format: Format::Xrgb8888, y_invert: false, data }
}

pub(super) fn rgb(x: i64, y: i64) -> Rgb {
    Rgb(x as u8, y as u8, 7)
}
