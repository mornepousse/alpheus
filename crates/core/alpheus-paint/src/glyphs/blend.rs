//! A glyph's pixel blended onto the buffer.

use cosmic_text::{Color, SwashContent, SwashImage};

/// Blends a glyph pixel (color and coverage) onto the background.
pub fn blend(px: &mut [u8], width: u32, height: u32, x: i32, y: i32, c: Color) {
    if x < 0 || y < 0 || x as u32 >= width || y as u32 >= height {
        return;
    }
    let a = u32::from(c.a());
    if a == 0 {
        return;
    }
    // x and y are positive and in bounds here: usize right away.
    let o = (y as usize * width as usize + x as usize) * 4;
    let src = [c.b(), c.g(), c.r()];
    for k in 0..3 {
        px[o + k] = ((u32::from(src[k]) * a + u32::from(px[o + k]) * (255 - a)) / 255) as u8;
    }
    // Premultiplied "over": an opaque destination stays exactly 255 (flat, popups: unchanged);
    // a transparent or translucent one (islands, translucent) keeps a valid premultiplied pixel.
    px[o + 3] = ((255 * a + u32::from(px[o + 3]) * (255 - a)) / 255) as u8;
}

/// A whole glyph image blended onto the buffer, the same pixels as `blend` called on each of its
/// pixels: `origin` is where its top-left pixel lands, and only the buffer's rows in
/// [rows.0, rows.1) are touched. The clip is worked out once per row, so the inner loop has no
/// bounds test, and a fully transparent or fully opaque pixel skips the arithmetic.
pub fn blit(px: &mut [u8], width: u32, rows: (u32, u32), origin: (i32, i32), image: &SwashImage, tint: Color) {
    let (w, h) = (image.placement.width as usize, image.placement.height as usize);
    let per = if image.content == SwashContent::Color { 4 } else { 1 };
    if w == 0 || image.content == SwashContent::SubpixelMask || image.data.len() < w * h * per {
        return;
    }
    // The columns of the image that land inside the buffer.
    let first = i64::from(origin.0).saturating_neg().max(0);
    let last = (i64::from(width) - i64::from(origin.0)).min(w as i64);
    if first >= last {
        return;
    }
    let (first, last) = (first as usize, last as usize);
    let left = (i64::from(origin.0) + first as i64) as usize;
    let rgb = [tint.b(), tint.g(), tint.r()];
    for j in 0..h {
        let y = i64::from(origin.1) + j as i64;
        if y < i64::from(rows.0) || y >= i64::from(rows.1) {
            continue;
        }
        let start = (y as usize * width as usize + left) * 4;
        let dst = px[start..start + (last - first) * 4].as_chunks_mut::<4>().0.iter_mut();
        let src = &image.data[(j * w + first) * per..(j * w + last) * per];
        if per == 4 {
            for (d, s) in dst.zip(src.as_chunks::<4>().0) {
                composite(d, [s[2], s[1], s[0]], s[3]);
            }
        } else {
            for (d, &a) in dst.zip(src) {
                composite(d, rgb, a);
            }
        }
    }
}

/// One premultiplied "over" of `bgr` at coverage `a` onto the pixel `d` (as `blend` does it).
#[inline]
fn composite(d: &mut [u8], bgr: [u8; 3], a: u8) {
    match a {
        0 => {}
        255 => d.copy_from_slice(&[bgr[0], bgr[1], bgr[2], 255]),
        _ => {
            let a = u32::from(a);
            for k in 0..3 {
                d[k] = ((u32::from(bgr[k]) * a + u32::from(d[k]) * (255 - a)) / 255) as u8;
            }
            d[3] = ((255 * a + u32::from(d[3]) * (255 - a)) / 255) as u8;
        }
    }
}
