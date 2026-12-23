//! The frame of a capture and its maths: the pixel formats, the stride and the crop, the output's
//! scale and rotation. Pure: no protocol, no buffer, no thread.
//!
//! Never: read outside `data` (a short buffer gives opaque black rows, never a panic); name the
//! protocol (the shm side of a `Format` is in `screencopy`); log.
//! See: docs/features/captures.md

use super::Rect;

/// How an output shows its buffer: the eight turns and mirrors of `wl_output`, under the protocol's
/// names. The glue turns the protocol's value into this one (`screencopy::transform_of`), so the
/// frame's maths name no protocol.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Transform {
    Normal,
    _90,
    _180,
    _270,
    Flipped,
    Flipped90,
    Flipped180,
    Flipped270,
}

/// The pixel layouts a capture is read in (little-endian shm words). `wl_shm` guarantees the first
/// two; the others are what wlroots sometimes announces first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// Bytes B, G, R, A.
    Argb8888,
    /// Bytes B, G, R, unused.
    Xrgb8888,
    /// Bytes R, G, B, A.
    Abgr8888,
    /// Bytes R, G, B, unused.
    Xbgr8888,
}

impl Format {
    /// One pixel's four bytes as RGBA. An `X` format has no alpha: opaque.
    fn rgba(self, p: [u8; 4]) -> [u8; 4] {
        match self {
            Format::Argb8888 => [p[2], p[1], p[0], p[3]],
            Format::Xrgb8888 => [p[2], p[1], p[0], 255],
            Format::Abgr8888 => p,
            Format::Xbgr8888 => [p[0], p[1], p[2], 255],
        }
    }
}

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
pub(crate) fn cut_size(frame: &Frame, area: Rect) -> (u32, u32) {
    let (x0, y0, x1, y1) = clip(frame, area);
    ((x1 - x0) as u32, (y1 - y0) as u32)
}

/// A logical area of an output (`logical_size` big, its own origin at 0, 0) as buffer pixels:
/// scaled, and turned back through the output's `transform`. wlroots hands the buffer in the
/// output's native orientation, as `grim` reads it, so a rotated output is un-rotated here:
/// the compositor shows `transform(buffer)`.
pub(crate) fn map_area(logical: Rect, scale: f64, transform: Transform, logical_size: (u32, u32)) -> Rect {
    let (dw, dh) = (f64::from(logical_size.0), f64::from(logical_size.1));
    // Continuous coordinates: the two corners map, and the box between them is the answer.
    let corner = |dx: f64, dy: f64| -> (f64, f64) {
        match transform {
            Transform::_90 => (dh - dy, dx),
            Transform::_180 => (dw - dx, dh - dy),
            Transform::_270 => (dy, dw - dx),
            Transform::Flipped => (dw - dx, dy),
            Transform::Flipped90 => (dy, dx),
            Transform::Flipped180 => (dx, dh - dy),
            Transform::Flipped270 => (dh - dy, dw - dx),
            Transform::Normal => (dx, dy),
        }
    };
    let (x, y) = (f64::from(logical.x), f64::from(logical.y));
    let a = corner(x, y);
    let b = corner(x + f64::from(logical.width), y + f64::from(logical.height));
    let (left, right) = (a.0.min(b.0) * scale, a.0.max(b.0) * scale);
    let (top, bottom) = (a.1.min(b.1) * scale, a.1.max(b.1) * scale);
    // The edges round, not the size: two areas side by side stay side by side.
    let (left, right, top, bottom) = (left.round(), right.round(), top.round(), bottom.round());
    Rect { x: left as i32, y: top as i32, width: (right - left) as u32, height: (bottom - top) as u32 }
}

/// Whether `transform` turns the output a quarter: its buffer's width is then its shown height.
pub(crate) fn turned_a_quarter(transform: Transform) -> bool {
    matches!(transform, Transform::_90 | Transform::_270 | Transform::Flipped90 | Transform::Flipped270)
}

/// The buffer pixel of the pixel (x, y) as the output shows it, `shown` (width, height) being the
/// output's size in shown pixels: `map_area` of a 1 × 1 area at scale 1, without the floats, for the
/// colour picker, which reads one pixel at a time.
pub(crate) fn buffer_pixel(transform: Transform, (x, y): (i64, i64), shown: (u32, u32)) -> (i64, i64) {
    let (w, h) = (i64::from(shown.0), i64::from(shown.1));
    match transform {
        Transform::_90 => (h - y - 1, x),
        Transform::_180 => (w - x - 1, h - y - 1),
        Transform::_270 => (y, w - x - 1),
        Transform::Flipped => (w - x - 1, y),
        Transform::Flipped90 => (y, x),
        Transform::Flipped180 => (x, h - y - 1),
        Transform::Flipped270 => (h - y - 1, w - x - 1),
        Transform::Normal => (x, y),
    }
}

/// The pixel (x, y) of `frame`, in buffer pixels with the top row first, as RGBA; None outside the
/// frame or past a `data` too short for it.
pub(crate) fn pixel(frame: &Frame, x: i64, y: i64) -> Option<[u8; 4]> {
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
pub(crate) fn buffer_area(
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

#[cfg(test)]
mod tests;
