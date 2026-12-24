//! The frame of a capture and its maths: the pixel formats, the stride and the crop, the output's
//! scale and rotation. Pure: no protocol, no buffer, no thread.
//!
//! Never: read outside `data` (a short buffer gives opaque black rows, never a panic); name the
//! protocol (the shm side of a `Format` is in `screencopy`); log.
//! See: docs/features/captures.md

use crate::pixels::format::Format;
use crate::pixels::rect::Rect;
use crate::pixels::transform::{Transform, map_area, turned_a_quarter};

/// One captured output: the compositor's pixels, copied out of the shm buffer.
#[derive(Debug)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    /// Bytes between two rows.
    pub stride: u32,
    pub format: Format,
    /// The rows are stored bottom to top (the compositor's `y_invert` flag).
    pub y_invert: bool,
    pub data: Vec<u8>,
}

/// `area` of `frame` as RGBA, row-major, top row first. `area` is in buffer pixels (see
/// `map_area`); the part of it outside the frame is cut, so the result may be smaller (empty when
/// nothing is inside). A frame whose `data` is too short for its rows gives opaque black rows
/// rather than a panic.
pub fn to_rgba(frame: &Frame, area: Rect) -> Vec<u8> {
    let (x0, y0, x1, y1) = clip(frame, area);
    let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
    let mut out = Vec::with_capacity(w * h * 4);
    for row in y0..y1 {
        let src = if frame.y_invert { i64::from(frame.height) - 1 - row } else { row } as usize;
        let start = src * frame.stride as usize + x0 as usize * 4;
        match frame.data.get(start..start + w * 4) {
            Some(bytes) => {
                for p in bytes.as_chunks::<4>().0 {
                    out.extend_from_slice(&frame.format.rgba(*p));
                }
            }
            None => out.extend(std::iter::repeat_n([0, 0, 0, 255], w).flatten()),
        }
    }
    out
}

/// The part of `area` inside `frame`, as (left, top, right, bottom) in buffer pixels.
fn clip(frame: &Frame, area: Rect) -> (i64, i64, i64, i64) {
    let x0 = i64::from(area.x).clamp(0, i64::from(frame.width));
    let y0 = i64::from(area.y).clamp(0, i64::from(frame.height));
    let x1 = (i64::from(area.x) + i64::from(area.width)).clamp(x0, i64::from(frame.width));
    let y1 = (i64::from(area.y) + i64::from(area.height)).clamp(y0, i64::from(frame.height));
    (x0, y0, x1, y1)
}

/// The width and height of what `to_rgba` returns for `area`: the part of it inside the frame.
pub fn cut_size(frame: &Frame, area: Rect) -> (u32, u32) {
    let (x0, y0, x1, y1) = clip(frame, area);
    ((x1 - x0) as u32, (y1 - y0) as u32)
}

/// The pixel (x, y) of `frame`, in buffer pixels with the top row first, as RGBA; None outside the
/// frame or past a `data` too short for it.
pub fn pixel(frame: &Frame, x: i64, y: i64) -> Option<[u8; 4]> {
    if x < 0 || y < 0 || x >= i64::from(frame.width) || y >= i64::from(frame.height) {
        return None;
    }
    let row = if frame.y_invert { i64::from(frame.height) - 1 - y } else { y } as usize;
    let start = row * frame.stride as usize + x as usize * 4;
    let p: [u8; 4] = frame.data.get(start..start + 4)?.try_into().ok()?;
    Some(frame.format.rgba(p))
}

/// `logical_area` of an output as pixels of its captured `frame` (width, height): `map_area` with the
/// scale read off the frame (its width over the output's logical width, the height when the output
/// is turned a quarter), so a fractional scale maps exactly. Without a `logical_size` (the compositor
/// gave no xdg-output) the output's integer `scale_factor` (below 1 read as 1) is the scale and the
/// logical size follows from the frame.
pub fn buffer_area(
    frame: (u32, u32),
    logical_area: Rect,
    logical_size: Option<(u32, u32)>,
    scale_factor: i32,
    transform: Transform,
) -> Rect {
    let quarter = turned_a_quarter(transform);
    match logical_size.filter(|(w, h)| *w > 0 && *h > 0) {
        Some(size) => {
            let across = if quarter { frame.1 } else { frame.0 };
            map_area(logical_area, f64::from(across) / f64::from(size.0), transform, size)
        }
        None => {
            let scale = scale_factor.max(1) as u32;
            let (w, h) = if quarter { (frame.1, frame.0) } else { frame };
            map_area(logical_area, f64::from(scale), transform, (w / scale, h / scale))
        }
    }
}
