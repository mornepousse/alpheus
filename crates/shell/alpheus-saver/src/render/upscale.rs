//! Nearest-neighbor integer upscaler from a low-res `Canvas` to a physical `wl_shm` BGRA buffer.
//!
//! Each logical pixel becomes a crisp `cell × cell` physical block. Rows are expanded once into
//! the first physical scanline and duplicated via `copy_from_slice` for the remaining `cell - 1`
//! scanlines, keeping 1080p/4K blits well under a millisecond.

use super::canvas::Canvas;

/// Computes the logical `(width, height)` canvas size for a physical output and block size `cell`.
pub fn logical_size(phys_w: u32, phys_h: u32, cell: u32) -> (u16, u16) {
    let c = cell.max(1);
    let lw = phys_w.div_ceil(c).clamp(1, u32::from(u16::MAX)) as u16;
    let lh = phys_h.div_ceil(c).clamp(1, u32::from(u16::MAX)) as u16;
    (lw, lh)
}

/// Blits `canvas` into `dst` (physical `phys_w × phys_h`, 4 bytes/pixel) with integer scale `cell`.
///
/// Handles physical dimensions that are not exact multiples of `cell` by clipping cleanly at the
/// right and bottom edges. Never panics even on undersized buffers.
pub fn blit(canvas: &Canvas, dst: &mut [u8], phys_w: u32, phys_h: u32, cell: u32) {
    let c = cell.max(1) as usize;
    let pw = phys_w as usize;
    let ph = phys_h as usize;
    let lw = usize::from(canvas.width());
    let lh = usize::from(canvas.height());
    let row_bytes = pw.saturating_mul(4);
    if pw == 0 || ph == 0 || lw == 0 || lh == 0 || dst.len() < row_bytes.saturating_mul(ph) {
        return;
    }

    let src = canvas.pixels();
    for ly in 0..lh {
        let py0 = ly * c;
        if py0 >= ph {
            break;
        }
        let first_start = py0 * row_bytes;
        let first_end = first_start + row_bytes;
        let src_row_start = ly * lw;
        let Some(src_row) = src.get(src_row_start..src_row_start + lw) else {
            break;
        };
        if let Some(out_row) = dst.get_mut(first_start..first_end) {
            let mut px = 0usize;
            for &word in src_row {
                if px >= pw {
                    break;
                }
                let bytes = word.to_ne_bytes();
                let count = c.min(pw - px);
                for k in 0..count {
                    let o = (px + k) * 4;
                    if let Some(slot) = out_row.get_mut(o..o + 4) {
                        slot.copy_from_slice(&bytes);
                    }
                }
                px += count;
            }
        }
        // Duplicate the expanded scanline across the remaining `cell - 1` rows of this block.
        let py1 = (py0 + c).min(ph);
        for py in (py0 + 1)..py1 {
            let dst_start = py * row_bytes;
            dst.copy_within(first_start..first_end, dst_start);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::palette::pack;
    use alpheus_common::theme::rgb::Rgb;

    #[test]
    fn logical_size_rounds_up_and_clamps() {
        assert_eq!(logical_size(1920, 1080, 6), (320, 180));
        assert_eq!(logical_size(3840, 2160, 12), (320, 180));
        assert_eq!(logical_size(1366, 768, 6), (228, 128));
        assert_eq!(logical_size(0, 0, 0), (1, 1));
    }

    #[test]
    fn blit_replicates_each_logical_pixel_into_an_exact_block() {
        let a = pack(Rgb(10, 20, 30));
        let b = pack(Rgb(40, 50, 60));
        let mut canvas = Canvas::new(2, 2);
        canvas.set(0, 0, a);
        canvas.set(1, 0, b);
        canvas.set(0, 1, b);
        canvas.set(1, 1, a);

        // Non-multiple physical size: 5×5 with cell=3 -> first block is 3×3, second is clipped to 2.
        let (pw, ph, cell) = (5, 5, 3);
        let mut buf = vec![0u8; pw * ph * 4];
        blit(&canvas, &mut buf, pw as u32, ph as u32, cell);

        let at = |x: usize, y: usize| -> [u8; 4] {
            let o = (y * pw + x) * 4;
            [buf[o], buf[o + 1], buf[o + 2], buf[o + 3]]
        };
        for y in 0..ph {
            for x in 0..pw {
                let expected = if (x / 3) ^ (y / 3) == 0 { a } else { b };
                assert_eq!(at(x, y), expected.to_ne_bytes(), "mismatch at ({x}, {y})");
            }
        }
    }

    #[test]
    fn undersized_buffer_is_a_safe_noop() {
        let canvas = Canvas::new(4, 4);
        let mut tiny = vec![0u8; 8];
        blit(&canvas, &mut tiny, 20, 20, 5);
    }
}
