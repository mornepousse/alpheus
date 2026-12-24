//! `Transform`, how an output shows its buffer, and the maths of its turns and mirrors.
//!
//! Never: name the protocol; log.
//! See: docs/features/captures.md

use crate::pixels::rect::Rect;

/// How an output shows its buffer: the eight turns and mirrors of `wl_output`, under the protocol's
/// names. The glue turns the protocol's value into this one (`screencopy::transform_of`), so the
/// frame's maths name no protocol.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transform {
    Normal,
    _90,
    _180,
    _270,
    Flipped,
    Flipped90,
    Flipped180,
    Flipped270,
}

/// A logical area of an output (`logical_size` big, its own origin at 0, 0) as buffer pixels:
/// scaled, and turned back through the output's `transform`. wlroots hands the buffer in the
/// output's native orientation, as `grim` reads it, so a rotated output is un-rotated here:
/// the compositor shows `transform(buffer)`.
pub fn map_area(logical: Rect, scale: f64, transform: Transform, logical_size: (u32, u32)) -> Rect {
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
pub fn turned_a_quarter(transform: Transform) -> bool {
    matches!(transform, Transform::_90 | Transform::_270 | Transform::Flipped90 | Transform::Flipped270)
}

/// The buffer pixel of the pixel (x, y) as the output shows it, `shown` (width, height) being the
/// output's size in shown pixels: `map_area` of a 1 × 1 area at scale 1, without the floats, for the
/// colour picker, which reads one pixel at a time.
pub fn buffer_pixel(transform: Transform, (x, y): (i64, i64), shown: (u32, u32)) -> (i64, i64) {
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
