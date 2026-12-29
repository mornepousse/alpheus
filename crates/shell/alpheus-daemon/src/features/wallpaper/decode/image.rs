//! The decoded image and its cover-and-crop to a buffer size.

use crate::features::wallpaper::decode::format::Format;
use crate::features::wallpaper::decode::size::Size;

pub struct Image {
    pub size: Size,
    pub format: Format,
    pub data: Vec<u8>,
}

/// The smallest source size that still covers every size of `sizes` (cover = scale to fill, crop),
/// never more than the source. The source itself for no size.
pub fn cover_request(source: Size, sizes: &[Size]) -> Size {
    let (sw, sh) = (u64::from(source.0.max(1)), u64::from(source.1.max(1)));
    let mut need = (0u64, 0u64);
    for &(dw, dh) in sizes {
        let (dw, dh) = (u64::from(dw), u64::from(dh));
        // The binding axis is the one whose ratio to the source is larger.
        let (w, h) = if dw * sh >= dh * sw { (dw, (sh * dw).div_ceil(sw)) } else { ((sw * dh).div_ceil(sh), dh) };
        need = (need.0.max(w), need.1.max(h));
    }
    if sizes.is_empty() {
        return source;
    }
    (u32::try_from(need.0.min(sw)).unwrap_or(source.0), u32::try_from(need.1.min(sh)).unwrap_or(source.1))
}

/// One source pixel as `[r, g, b]`, alpha blended over `under`.
fn blended(image: &Image, x: usize, y: usize, under: [u32; 3]) -> [u32; 3] {
    let ch = image.format.channels();
    let at = (y * image.size.0 as usize + x) * ch;
    let Some(p) = image.data.get(at..at + ch) else { return under };
    let s = |i: usize| u32::from(p.get(i).copied().unwrap_or(0));
    let (rgb, alpha) = match image.format {
        Format::Gray => ([s(0); 3], 255),
        Format::GrayAlpha => ([s(0); 3], s(1)),
        Format::Rgb => ([s(0), s(1), s(2)], 255),
        Format::Rgba => ([s(0), s(1), s(2)], s(3)),
        Format::Cmyk => {
            let key = 255 - s(3);
            ([(255 - s(0)) * key / 255, (255 - s(1)) * key / 255, (255 - s(2)) * key / 255], 255)
        }
    };
    if alpha == 255 {
        return rgb;
    }
    let mix = |c: u32, u: u32| (c * alpha + u * (255 - alpha) + 127) / 255;
    let ([r, g, b], [ur, ug, ub]) = (rgb, under);
    [mix(r, ur), mix(g, ug), mix(b, ub)]
}

/// For each destination index, the two source indexes around its centre and the weight (0..256)
/// of the second.
fn taps(len: u32, source: u32, scale: f32, offset: f32) -> Vec<(usize, usize, u32)> {
    let last = source.saturating_sub(1) as f32;
    (0..len)
        .map(|d| {
            let at = ((d as f32 + 0.5) / scale + offset - 0.5).clamp(0.0, last);
            let i0 = at.floor();
            let weight = ((at - i0) * 256.0) as u32;
            (i0 as usize, (i0 as usize + 1).min(last as usize), weight.min(255))
        })
        .collect()
}

/// One XRGB8888 frame (little-endian B,G,R,X; `w * h * 4` bytes), cover-and-crop, centred,
/// bilinear, alpha blended over `under` (0x00RRGGBB).
#[cfg(test)]
pub fn cover(image: &Image, size: Size, under: u32) -> Vec<u8> {
    let mut out = vec![0; size.0 as usize * size.1 as usize * 4];
    cover_into(image, size, under, &mut out);
    out
}

/// `cover` written into `out` (`w * h * 4` bytes), which may be the shm pool itself: the frame
/// is made once, where the compositor reads it. A shorter `out` is filled as far as it goes.
pub(super) fn cover_into(image: &Image, size: Size, under: u32, out: &mut [u8]) {
    let (dw, dh) = size;
    let base = [(under >> 16) & 255, (under >> 8) & 255, under & 255];
    let mut pixels = out.as_chunks_mut::<4>().0.iter_mut();
    let (sw, sh) = image.size;
    if sw == 0 || sh == 0 {
        let [r, g, b] = base;
        pixels.for_each(|p| *p = [b as u8, g as u8, r as u8, 0]);
        return;
    }
    let scale = (dw as f32 / sw as f32).max(dh as f32 / sh as f32);
    let ox = (sw as f32 - dw as f32 / scale) / 2.0;
    let oy = (sh as f32 - dh as f32 / scale) / 2.0;
    let cols = taps(dw, sw, scale, ox);
    for (y0, y1, wy) in taps(dh, sh, scale, oy) {
        for &(x0, x1, wx) in &cols {
            let rgb = if wx == 0 && wy == 0 {
                blended(image, x0, y0, base)
            } else {
                let (a, b) = (blended(image, x0, y0, base), blended(image, x1, y0, base));
                let (c, d) = (blended(image, x0, y1, base), blended(image, x1, y1, base));
                let mut rgb = [0u32; 3];
                for (i, v) in rgb.iter_mut().enumerate() {
                    let g = |p: [u32; 3]| p.get(i).copied().unwrap_or(0);
                    let top = g(a) * (256 - wx) + g(b) * wx;
                    let bottom = g(c) * (256 - wx) + g(d) * wx;
                    *v = (top * (256 - wy) + bottom * wy + 32768) >> 16;
                }
                rgb
            };
            let [r, g, b] = rgb;
            let Some(p) = pixels.next() else { return };
            *p = [b as u8, g as u8, r as u8, 0];
        }
    }
}
