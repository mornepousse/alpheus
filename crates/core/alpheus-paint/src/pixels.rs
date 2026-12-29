//! Pixel primitives over a premultiplied ARGB8888 buffer (bytes B, G, R, A), as `wl_shm` takes it.

use alpheus_common::theme::rgb::Rgb;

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

/// Draws the RGBA8 image `src` (width, height, bytes) into `area` (x, y, width, height) of a BGRA
/// buffer `width` × `height` px: scaled down to fit with its aspect kept, never up, centred; each
/// destination pixel is the box average of its source rectangle (alpha-weighted), blended over the
/// pixel already in the buffer (the card, the band or the frame under it). Nothing is written outside `area` or the buffer, and a source shorter than its stated
/// size, an empty one or an empty area draws nothing.
pub fn blit_scaled(px: &mut [u8], width: u32, height: u32, area: (u32, u32, u32, u32), src: (u32, u32, &[u8])) {
    let (ax, ay, aw, ah) = area;
    let (sw, sh, data) = src;
    let needed = (u64::from(sw) * u64::from(sh)).saturating_mul(4);
    if aw == 0 || ah == 0 || sw == 0 || sh == 0 || (data.len() as u64) < needed {
        return;
    }
    // The fitted size: whole when it fits, else limited by the tighter side (cross products, no float).
    let (dw, dh) = if sw <= aw && sh <= ah {
        (sw, sh)
    } else if u64::from(sw) * u64::from(ah) >= u64::from(sh) * u64::from(aw) {
        (aw, ((u64::from(sh) * u64::from(aw) / u64::from(sw)).max(1)) as u32)
    } else {
        (((u64::from(sw) * u64::from(ah) / u64::from(sh)).max(1)) as u32, ah)
    };
    let (ox, oy) = (ax.saturating_add((aw - dw) / 2), ay.saturating_add((ah - dh) / 2));
    let span = |i: u32, d: u32, s: u32| {
        let from = (u64::from(i) * u64::from(s) / u64::from(d)) as u32;
        let to = ((u64::from(i + 1) * u64::from(s) / u64::from(d)) as u32).max(from + 1).min(s);
        (from, to)
    };
    for j in 0..dh {
        let y = oy.saturating_add(j);
        if y >= height {
            break;
        }
        let (y0, y1) = span(j, dh, sh);
        for i in 0..dw {
            let x = ox.saturating_add(i);
            if x >= width {
                break;
            }
            let (x0, x1) = span(i, dw, sw);
            let (mut sum, mut alpha, mut n) = ([0u64; 3], 0u64, 0u64);
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let o = (sy as usize * sw as usize + sx as usize) * 4;
                    if let Some(&[r, g, b, a]) = data.get(o..o + 4).and_then(|p| <&[u8; 4]>::try_from(p).ok()) {
                        let a = u64::from(a);
                        sum = [sum[0] + u64::from(r) * a, sum[1] + u64::from(g) * a, sum[2] + u64::from(b) * a];
                        alpha += a;
                        n += 1;
                    }
                }
            }
            if n == 0 {
                continue;
            }
            // Premultiplied average over the destination with what alpha leaves: out = P + dst * (1 - A).
            let a = alpha / n;
            let mix = |p: u64, under: u8| ((p / (255 * n)) + u64::from(under) * (255 - a) / 255).min(255) as u8;
            let o = (y as usize * width as usize + x as usize) * 4;
            if let Some(dst) = px.get_mut(o..o + 4) {
                let out = [mix(sum[2], dst[0]), mix(sum[1], dst[1]), mix(sum[0], dst[2]), 255];
                dst.copy_from_slice(&out);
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

    const BORDER: u8 = 0x11;

    /// A `w`×`h` buffer of border bytes.
    fn buffer(w: u32, h: u32) -> Vec<u8> {
        vec![BORDER; w as usize * h as usize * 4]
    }

    fn at(px: &[u8], w: u32, x: u32, y: u32) -> &[u8] {
        let o = (y as usize * w as usize + x as usize) * 4;
        px.get(o..o + 4).unwrap_or(&[])
    }

    fn solid(w: u32, h: u32, rgba: [u8; 4]) -> Vec<u8> {
        rgba.iter().copied().cycle().take(w as usize * h as usize * 4).collect()
    }

    #[test]
    fn blit_scales_down_never_up() {
        let red = solid(4, 4, [255, 0, 0, 255]);
        // Into a 2x2 area at (3, 3): its 4 pixels are red (BGRA), the rest untouched.
        let mut px = buffer(10, 10);
        blit_scaled(&mut px, 10, 10, (3, 3, 2, 2), (4, 4, &red));
        for y in 0..10 {
            for x in 0..10 {
                let inside = (3..5).contains(&x) && (3..5).contains(&y);
                let want: &[u8] = if inside { &[0, 0, 255, 255] } else { &[BORDER; 4] };
                assert_eq!(at(&px, 10, x, y), want, "{x},{y}");
            }
        }
        // Into an 8x8 area at (1, 1): a 4x4 block centred at (3, 3), the border untouched.
        let mut px = buffer(10, 10);
        blit_scaled(&mut px, 10, 10, (1, 1, 8, 8), (4, 4, &red));
        for y in 0..10 {
            for x in 0..10 {
                let inside = (3..7).contains(&x) && (3..7).contains(&y);
                let want: &[u8] = if inside { &[0, 0, 255, 255] } else { &[BORDER; 4] };
                assert_eq!(at(&px, 10, x, y), want, "{x},{y}");
            }
        }
    }

    #[test]
    fn blit_keeps_the_aspect_and_averages() {
        // A 4x2 source (left half white, right half black) into a 2x2 area: 2x1 pixels, centred in y.
        let mut src = Vec::new();
        for _ in 0..2 {
            src.extend([255, 255, 255, 255, 255, 255, 255, 255, 0, 0, 0, 255, 0, 0, 0, 255]);
        }
        let mut px = buffer(2, 3);
        blit_scaled(&mut px, 2, 3, (0, 0, 2, 3), (4, 2, &src));
        assert_eq!(at(&px, 2, 0, 1), [255, 255, 255, 255]);
        assert_eq!(at(&px, 2, 1, 1), [0, 0, 0, 255]);
        assert_eq!(at(&px, 2, 0, 0), [BORDER; 4]);
        // Averaged: a 2x1 source of white and black into a 1x1 area is mid grey.
        let mut px = buffer(1, 1);
        blit_scaled(&mut px, 1, 1, (0, 0, 1, 1), (2, 1, &[255, 255, 255, 255, 0, 0, 0, 255]));
        assert_eq!(at(&px, 1, 0, 0), [127, 127, 127, 255]);
    }

    #[test]
    fn blit_blends_alpha_and_clips() {
        // Half-transparent white over (10, 20, 30): about half way.
        let mut px = solid(1, 1, [30, 20, 10, 255]);
        blit_scaled(&mut px, 1, 1, (0, 0, 1, 1), (1, 1, &[255, 255, 255, 128]));
        let p = at(&px, 1, 0, 0);
        assert!(p.get(3) == Some(&255));
        for (got, base) in [(p.first(), 30u8), (p.get(1), 20), (p.get(2), 10)] {
            let want = (255 * 128 + u32::from(base) * 127) / 255;
            assert!(got.is_some_and(|g| u32::from(*g).abs_diff(want) <= 1), "{got:?} vs {want}");
        }
        // An area that hangs past the buffer writes nothing out of it and keeps what it covers.
        let red = solid(4, 4, [255, 0, 0, 255]);
        let mut px = buffer(3, 3);
        blit_scaled(&mut px, 3, 3, (2, 2, 4, 4), (4, 4, &red));
        assert_eq!(px.len(), 36);
        assert_eq!(at(&px, 3, 2, 2), [0, 0, 255, 255]);
        assert_eq!(at(&px, 3, 1, 1), [BORDER; 4]);
        // An area wholly outside, or empty, draws nothing.
        let mut px = buffer(3, 3);
        blit_scaled(&mut px, 3, 3, (5, 5, 2, 2), (4, 4, &red));
        blit_scaled(&mut px, 3, 3, (0, 0, 0, 2), (4, 4, &red));
        assert!(px.iter().all(|b| *b == BORDER));
    }

    #[test]
    fn blit_blends_over_the_pixel_already_there() {
        // Half-transparent white over a destination of (10, 20, 30) written as BGRA: about half way,
        // whatever the caller thinks the surface colour is.
        let mut px = solid(1, 1, [30, 20, 10, 255]);
        blit_scaled(&mut px, 1, 1, (0, 0, 1, 1), (1, 1, &[255, 255, 255, 128]));
        for (got, base) in [(px.first(), 30u8), (px.get(1), 20), (px.get(2), 10)] {
            let want = (255 * 128 + u32::from(base) * 127) / 255;
            assert!(got.is_some_and(|g| u32::from(*g).abs_diff(want) <= 1), "{got:?} vs {want}");
        }
        // A transparent source leaves the destination as it was.
        let mut px = solid(1, 1, [30, 20, 10, 255]);
        blit_scaled(&mut px, 1, 1, (0, 0, 1, 1), (1, 1, &[255, 255, 255, 0]));
        assert_eq!(px, [30, 20, 10, 255]);
    }

    #[test]
    fn blit_refuses_a_short_source() {
        let mut px = buffer(4, 4);
        blit_scaled(&mut px, 4, 4, (0, 0, 4, 4), (4, 4, &[255; 10]));
        blit_scaled(&mut px, 4, 4, (0, 0, 4, 4), (0, 4, &[]));
        blit_scaled(&mut px, 4, 4, (0, 0, 4, 4), (u32::MAX, u32::MAX, &[1, 2, 3, 4]));
        assert!(px.iter().all(|b| *b == BORDER));
        // A buffer shorter than its stated size is not written past its end.
        let mut short = vec![BORDER; 8];
        blit_scaled(&mut short, 4, 4, (0, 0, 4, 4), (1, 1, &[255, 0, 0, 255]));
        assert_eq!(short.len(), 8);
    }
}
