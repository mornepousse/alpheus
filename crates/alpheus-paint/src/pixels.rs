//! Pixel primitives over a premultiplied ARGB8888 buffer (bytes B, G, R, A), as `wl_shm` takes it.

use alpheus_common::theme::Rgb;

/// Flat fill over [x0, x1) × [0, height).
pub fn fill(px: &mut [u8], width: u32, x0: u32, x1: u32, height: u32, Rgb(r, g, b): Rgb) {
    for y in 0..height {
        for x in x0..x1.min(width) {
            // usize right away: `(y * width + x) * 4` can overflow u32 on a
            // large buffer before the conversion.
            let o = (y as usize * width as usize + x as usize) * 4;
            px[o..o + 4].copy_from_slice(&[b, g, r, 0xff]);
        }
    }
}

/// Flat fill over x ∈ [x.0, x.1), y ∈ [y.0, y.1), clipped to the buffer.
pub fn rect(px: &mut [u8], width: u32, height: u32, x: (u32, u32), y: (u32, u32), Rgb(r, g, b): Rgb) {
    for yy in y.0..y.1.min(height) {
        for xx in x.0..x.1.min(width) {
            let o = (yy as usize * width as usize + xx as usize) * 4;
            px[o..o + 4].copy_from_slice(&[b, g, r, 0xff]);
        }
    }
}

/// The colour of the pixel at `x`, `y` of a BGRA buffer `width` px wide; None past its row's end
/// or the buffer's.
pub fn pixel(px: &[u8], width: u32, x: u32, y: u32) -> Option<Rgb> {
    if x >= width {
        return None;
    }
    let o = (y as usize * width as usize + x as usize) * 4;
    px.get(o..o + 3).map(|p| Rgb(p[2], p[1], p[0]))
}
/// `c` at `alpha` % over `base`, per channel, rounded.
pub fn mix(c: Rgb, base: Rgb, alpha: u16) -> Rgb {
    let a = u32::from(alpha.min(100));
    let m = |c: u8, b: u8| ((u32::from(c) * a + u32::from(b) * (100 - a) + 50) / 100) as u8;
    Rgb(m(c.0, base.0), m(c.1, base.1), m(c.2, base.2))
}

/// Physical x of cell `col`'s left edge for cells `advance` physical px wide: the painter's own
/// rounding (`paint_cells`), shared by every pass and the opaque region.
pub fn cell_edge(col: u16, advance: f32) -> u32 {
    (f32::from(col) * advance).round().max(0.0) as u32
}

/// `c` at `alpha`, premultiplied, as the buffer's bytes (B, G, R, A).
pub fn premultiplied(Rgb(r, g, b): Rgb, alpha: u8) -> [u8; 4] {
    let m = |c: u8| ((u16::from(c) * u16::from(alpha) + 127) / 255) as u8;
    [m(b), m(g), m(r), alpha]
}

/// Writes `pixel` over x ∈ [x.0, x.1), y ∈ [y.0, y.1), clipped to the buffer (whatever was there
/// is replaced, alpha included).
pub fn fill_rect(px: &mut [u8], width: u32, height: u32, x: (u32, u32), y: (u32, u32), pixel: [u8; 4]) {
    for yy in y.0..y.1.min(height) {
        for xx in x.0..x.1.min(width) {
            let o = (yy as usize * width as usize + xx as usize) * 4;
            if let Some(dst) = px.get_mut(o..o + 4) {
                dst.copy_from_slice(&pixel);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pixel_written_is_premultiplied() {
        assert_eq!(premultiplied(Rgb(255, 128, 0), 255), [0, 128, 255, 255]);
        assert_eq!(premultiplied(Rgb(255, 128, 0), 128), [0, 64, 128, 128]);
        assert_eq!(premultiplied(Rgb(255, 255, 255), 0), [0, 0, 0, 0]);
    }
}
