//! The glyph blit against the pixel-by-pixel blend it replaces: same pixels, whatever the image,
//! the origin and the rows kept.

use crate::glyphs::blend::{blend, blit};
use cosmic_text::{Color, SwashContent, SwashImage};

/// A tiny deterministic generator: the tests need spread, not quality.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) as u32
    }

    /// A byte, with the extremes (0 and 255) over-represented: they are the fast paths.
    fn byte(&mut self) -> u8 {
        match self.next() % 4 {
            0 => 0,
            1 => 255,
            _ => (self.next() % 256) as u8,
        }
    }
}

fn image(rng: &mut Lcg, content: SwashContent) -> SwashImage {
    let (w, h) = (1 + rng.next() % 12, 1 + rng.next() % 12);
    let per = if content == SwashContent::Mask { 1 } else { 4 };
    let mut image = SwashImage::default();
    image.content = content;
    image.placement.left = (rng.next() % 9) as i32 - 4;
    image.placement.top = (rng.next() % 9) as i32 - 4;
    image.placement.width = w;
    image.placement.height = h;
    image.data = (0..w * h * per).map(|_| rng.byte()).collect();
    image
}

/// The old path: every pixel of the image through `blend`, the rows below `rows.0` skipped.
fn per_pixel(px: &mut [u8], width: u32, rows: (u32, u32), origin: (i32, i32), image: &SwashImage, tint: Color) {
    let (w, h) = (image.placement.width as usize, image.placement.height as usize);
    for j in 0..h {
        for i in 0..w {
            let c = match image.content {
                SwashContent::Color => {
                    let k = (j * w + i) * 4;
                    Color::rgba(image.data[k], image.data[k + 1], image.data[k + 2], image.data[k + 3])
                }
                _ => Color((u32::from(image.data[j * w + i]) << 24) | tint.0 & 0xFF_FF_FF),
            };
            let y = origin.1 + j as i32;
            if y >= i32::try_from(rows.0).unwrap_or(i32::MAX) {
                blend(px, width, rows.1, origin.0 + i as i32, y, c);
            }
        }
    }
}

#[test]
fn the_blit_draws_the_pixels_the_blend_drew() {
    let mut rng = Lcg(7);
    let (width, height) = (16u32, 14u32);
    for round in 0..600 {
        let content = if round % 2 == 0 { SwashContent::Mask } else { SwashContent::Color };
        let image = image(&mut rng, content);
        let origin = ((rng.next() % 28) as i32 - 8, (rng.next() % 26) as i32 - 8);
        let rows = (rng.next() % 6, height - rng.next() % 4);
        let tint = Color::rgb(rng.byte(), rng.byte(), rng.byte());
        let background: Vec<u8> = (0..width * height * 4).map(|_| rng.byte()).collect();
        let (mut old, mut new) = (background.clone(), background);
        per_pixel(&mut old, width, rows, origin, &image, tint);
        blit(&mut new, width, rows, origin, &image, tint);
        assert_eq!(old, new, "round {round}: {content:?} at {origin:?}, rows {rows:?}");
    }
}

/// Time of the old per-pixel path against the blit, on a colour emoji and on a text mask.
#[test]
#[ignore = "benchmark"]
fn bench_blit_against_blend() {
    let mut rng = Lcg(11);
    let (width, height) = (256u32, 64u32);
    for (content, side) in [(SwashContent::Color, 32), (SwashContent::Mask, 14)] {
        let mut image = image(&mut rng, content);
        let per = if content == SwashContent::Mask { 1 } else { 4 };
        image.placement.left = 0;
        image.placement.top = 0;
        image.placement.width = side;
        image.placement.height = side;
        image.data = (0..side * side * per).map(|_| rng.byte()).collect();
        let mut buffer = vec![0u8; (width * height * 4) as usize];
        let tint = Color::rgb(200, 100, 50);
        let runs = 20_000;
        let start = std::time::Instant::now();
        for n in 0..runs {
            per_pixel(&mut buffer, width, (0, height), ((n % 200) as i32, 8), &image, tint);
        }
        let old = start.elapsed();
        let start = std::time::Instant::now();
        for n in 0..runs {
            blit(&mut buffer, width, (0, height), ((n % 200) as i32, 8), &image, tint);
        }
        println!("{content:?} {side}px: per pixel {old:?}, blit {:?}", start.elapsed());
        std::hint::black_box(&buffer);
    }
}
