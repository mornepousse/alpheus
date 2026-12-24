//! A glyph's pixel blended onto the buffer.

use cosmic_text::Color;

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
