//! Low-resolution pixel-art `Canvas` with Bayer 4×4 dithering and clipped drawing primitives.

/// 4×4 Bayer ordered dithering thresholds (`0..16`).
const BAYER4: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

/// 64-entry sine lookup table scaled to `-127..=127` (zero float in hot animation loops).
const SIN64: [i8; 64] = [
    0, 12, 25, 37, 49, 60, 71, 81, 90, 98, 106, 112, 117, 122, 125, 126, 127, 126, 125, 122, 117, 112, 106, 98, 90, 81, 71, 60, 49, 37, 25,
    12, 0, -12, -25, -37, -49, -60, -71, -81, -90, -98, -106, -112, -117, -122, -125, -126, -127, -126, -125, -122, -117, -112, -106, -98,
    -90, -81, -71, -60, -49, -37, -25, -12,
];

/// Fast integer sine (`phase` wraps every 64 steps, returns `-127..=127`).
#[inline]
pub const fn sin64(phase: i32) -> i32 {
    SIN64[(phase & 63) as usize] as i32
}

/// Fast integer cosine (`phase` wraps every 64 steps, returns `-127..=127`).
#[inline]
pub const fn cos64(phase: i32) -> i32 {
    SIN64[((phase + 16) & 63) as usize] as i32
}

/// Low-resolution ARGB8888 canvas drawn by scenes before integer upscaling.
#[derive(Debug, Clone)]
pub struct Canvas {
    width: u16,
    height: u16,
    pixels: Vec<u32>,
}

impl Canvas {
    pub fn new(width: u16, height: u16) -> Self {
        let len = usize::from(width) * usize::from(height);
        Canvas { width, height, pixels: vec![0; len] }
    }

    /// Resizes the canvas in place, reusing allocation when possible.
    pub fn resize(&mut self, width: u16, height: u16) {
        self.width = width;
        self.height = height;
        self.pixels.resize(usize::from(width) * usize::from(height), 0);
    }

    #[inline]
    pub fn width(&self) -> u16 {
        self.width
    }

    #[inline]
    pub fn height(&self) -> u16 {
        self.height
    }

    #[inline]
    pub fn pixels(&self) -> &[u32] {
        &self.pixels
    }

    /// Fills the entire canvas with `color`.
    pub fn clear(&mut self, color: u32) {
        self.pixels.fill(color);
    }

    /// Copies dimensions and pixel contents from `other`, reusing allocation when sizes match.
    pub fn copy_from(&mut self, other: &Canvas) {
        self.width = other.width;
        self.height = other.height;
        self.pixels.clear();
        self.pixels.extend_from_slice(&other.pixels);
    }

    /// Bayer 4×4 cross-fade from `prev` into `self` (`progress_16` in `0..=16`: 0 = all `prev`, 16 = all `self`).
    pub fn dissolve_from(&mut self, prev: &Canvas, progress_16: u8) {
        if progress_16 >= 16 || self.width != prev.width || self.height != prev.height {
            return;
        }
        if progress_16 == 0 {
            self.pixels.copy_from_slice(&prev.pixels);
            return;
        }
        let w = usize::from(self.width);
        let h = usize::from(self.height);
        for y in 0..h {
            let bayer_row = BAYER4[y & 3];
            let start = y * w;
            let end = start + w;
            if let (Some(dst_row), Some(src_row)) = (self.pixels.get_mut(start..end), prev.pixels.get(start..end)) {
                for (x, (dst, &src)) in dst_row.iter_mut().zip(src_row).enumerate() {
                    if progress_16 <= bayer_row[x & 3] {
                        *dst = src;
                    }
                }
            }
        }
    }

    /// Reads one pixel if `(x, y)` lies inside the canvas.
    #[inline]
    pub fn get(&self, x: i32, y: i32) -> Option<u32> {
        if x < 0 || y < 0 {
            return None;
        }
        let (ux, uy) = (x as usize, y as usize);
        let (w, h) = (usize::from(self.width), usize::from(self.height));
        if ux < w && uy < h { self.pixels.get(uy * w + ux).copied() } else { None }
    }

    /// Sets one pixel if `(x, y)` lies inside the canvas.
    #[inline]
    pub fn set(&mut self, x: i32, y: i32, color: u32) {
        if x < 0 || y < 0 {
            return;
        }
        let (ux, uy) = (x as usize, y as usize);
        let (w, h) = (usize::from(self.width), usize::from(self.height));
        if ux < w
            && uy < h
            && let Some(slot) = self.pixels.get_mut(uy * w + ux)
        {
            *slot = color;
        }
    }

    /// Sets one pixel using Bayer 4×4 dithering with `density` in `0..=16`.
    #[inline]
    pub fn set_dither(&mut self, x: i32, y: i32, color: u32, density: u8) {
        if density == 0 {
            return;
        }
        if density >= 16 || bayer_hit(x, y, density) {
            self.set(x, y, color);
        }
    }

    /// Fills a clipped rectangle `(x, y, w, h)`.
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        if w <= 0 || h <= 0 || self.width == 0 || self.height == 0 {
            return;
        }
        let cw = i32::from(self.width);
        let ch = i32::from(self.height);
        let x0 = x.max(0).min(cw) as usize;
        let x1 = x.saturating_add(w).max(0).min(cw) as usize;
        let y0 = y.max(0).min(ch) as usize;
        let y1 = y.saturating_add(h).max(0).min(ch) as usize;
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let stride = usize::from(self.width);
        for yy in y0..y1 {
            let start = yy * stride + x0;
            let end = yy * stride + x1;
            if let Some(row) = self.pixels.get_mut(start..end) {
                row.fill(color);
            }
        }
    }

    /// Draws a dithered vertical gradient over the whole canvas from `ramp` (top = index 0).
    pub fn vertical_dither_gradient(&mut self, ramp: &[u32]) {
        if ramp.is_empty() || self.width == 0 || self.height == 0 {
            return;
        }
        if ramp.len() == 1 || self.height == 1 {
            self.clear(ramp[0]);
            return;
        }
        let w = usize::from(self.width);
        let h = usize::from(self.height);
        let segments = ramp.len() - 1;
        let denom = h - 1;
        for y in 0..h {
            // Fixed-point position in `0 ..= segments * 16`.
            let pos = y * segments * 16 / denom;
            let idx = (pos / 16).min(segments - 1);
            let frac = (pos - idx * 16).min(16) as u8;
            let c0 = ramp[idx];
            let c1 = ramp[idx + 1];
            let bayer_row = BAYER4[y & 3];
            let row_start = y * w;
            if let Some(row) = self.pixels.get_mut(row_start..row_start + w) {
                for (x, px) in row.iter_mut().enumerate() {
                    *px = if frac > bayer_row[x & 3] { c1 } else { c0 };
                }
            }
        }
    }

    /// Draws a filled pixel circle of radius `r` centred at `(cx, cy)`.
    pub fn circle(&mut self, cx: i32, cy: i32, r: i32, color: u32) {
        if r <= 0 {
            self.set(cx, cy, color);
            return;
        }
        let r2 = r * r;
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy <= r2 {
                    self.set(cx + dx, cy + dy, color);
                }
            }
        }
    }

    /// Draws a 1-pixel hollow ring of radius `r` centred at `(cx, cy)`.
    pub fn ring(&mut self, cx: i32, cy: i32, r: i32, color: u32) {
        if r <= 0 {
            self.set(cx, cy, color);
            return;
        }
        let inner = (r - 1) * (r - 1);
        let outer = r * r + r;
        for dy in -r..=r {
            for dx in -r..=r {
                let d2 = dx * dx + dy * dy;
                if d2 >= inner && d2 <= outer {
                    self.set(cx + dx, cy + dy, color);
                }
            }
        }
    }

    /// Draws a Bayer-dithered soft radial glow of radius `r` and peak density `max_density` (`1..=16`).
    pub fn dither_glow(&mut self, cx: i32, cy: i32, r: i32, color: u32, max_density: u8) {
        if r <= 0 || max_density == 0 {
            return;
        }
        let r2 = r * r;
        let y0 = (cy - r).max(0);
        let y1 = (cy + r).min(i32::from(self.height) - 1);
        let x0 = (cx - r).max(0);
        let x1 = (cx + r).min(i32::from(self.width) - 1);
        let cap = i32::from(max_density.min(16));
        for y in y0..=y1 {
            let dy = y - cy;
            for x in x0..=x1 {
                let dx = x - cx;
                let d2 = dx * dx + dy * dy;
                if d2 < r2 {
                    let t = i64::from(r2 - d2);
                    let r2_i64 = i64::from(r2);
                    // Quadratic falloff for a silky 16-bit radial halo.
                    let density = ((t * t * i64::from(cap)) / (r2_i64 * r2_i64).max(1)) as u8;
                    self.set_dither(x, y, color, density);
                }
            }
        }
    }

    /// Draws a crisp pixel-art sparkle cross (`+`) with a bright core and softer arms.
    pub fn sparkle(&mut self, x: i32, y: i32, arm: i32, core: u32, glow: u32) {
        self.set(x, y, core);
        for d in 1..=arm {
            let c = if d == 1 { core } else { glow };
            self.set(x - d, y, c);
            self.set(x + d, y, c);
            self.set(x, y - d, c);
            self.set(x, y + d, c);
        }
    }

    /// Draws a clipped Bresenham line from `(x0, y0)` to `(x1, y1)`.
    pub fn line(&mut self, mut x0: i32, mut y0: i32, x1: i32, y1: i32, color: u32) {
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        for _ in 0..=(dx.max(-dy).min(4096)) {
            self.set(x0, y0, color);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = err * 2;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }
}

/// Returns true when Bayer 4×4 dithering lights `(x, y)` for `density` in `0..=16`.
#[inline]
pub fn bayer_hit(x: i32, y: i32, density: u8) -> bool {
    density > BAYER4[(y & 3) as usize][(x & 3) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawing_out_of_bounds_never_panics() {
        let mut c = Canvas::new(8, 6);
        c.clear(1);
        c.set(-5, -2, 2);
        c.set(100, 100, 2);
        c.rect(-4, -4, 20, 20, 3);
        c.circle(0, 0, 10, 4);
        c.ring(7, 5, 6, 5);
        c.line(-10, -10, 20, 20, 6);
        assert_eq!(c.pixels().len(), 48);
    }

    #[test]
    fn vertical_gradient_covers_top_to_bottom() {
        let mut c = Canvas::new(4, 8);
        c.vertical_dither_gradient(&[10, 20, 30]);
        assert!(c.pixels()[..4].iter().all(|&p| p == 10));
        assert!(c.pixels()[28..32].iter().all(|&p| p == 30));
    }

    #[test]
    fn dissolve_from_blends_monotonically_from_prev_to_current() {
        let mut prev = Canvas::new(4, 4);
        prev.clear(1);
        let mut cur = Canvas::new(4, 4);
        cur.clear(2);

        let mut at0 = cur.clone();
        at0.dissolve_from(&prev, 0);
        assert!(at0.pixels().iter().all(|&p| p == 1));

        let mut at8 = cur.clone();
        at8.dissolve_from(&prev, 8);
        let count_new = at8.pixels().iter().filter(|&&p| p == 2).count();
        assert_eq!(count_new, 8);

        let mut at16 = cur.clone();
        at16.dissolve_from(&prev, 16);
        assert!(at16.pixels().iter().all(|&p| p == 2));
    }
}
