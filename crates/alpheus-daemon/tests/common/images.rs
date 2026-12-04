//! Generated wallpaper fixtures (a PNG, JPEGs, a progressive JPEG), never a committed photo: shared
//! by the memory and CPU suites, so both measure the same images.

/// A `w * h` RGB test pattern: smooth with a little structure, so every codec has work to do.
pub fn pattern(w: u32, h: u32, seed: u32) -> Vec<u8> {
    let mut data = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            let n = (x.wrapping_mul(2654435761) ^ y.wrapping_mul(40503) ^ seed.wrapping_mul(97)) >> 28;
            data.extend_from_slice(&[((x * 255 / w) + n) as u8, ((y * 255 / h) + n) as u8, (((x + y + seed * 37) >> 3) & 0xff) as u8]);
        }
    }
    data
}

/// A 64 x 32 PNG: the small image the other suites' remembered wallpaper is.
pub fn small_png() -> Vec<u8> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, 64, 32);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(&pattern(64, 32, 5)).unwrap();
    out
}

pub fn png_4k() -> Vec<u8> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, 3840, 2160);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(&pattern(3840, 2160, 1)).unwrap();
    out
}

pub fn jpeg(w: u32, h: u32, seed: u32, progressive: bool) -> Vec<u8> {
    let mut out = Vec::new();
    let mut e = jpeg_encoder::Encoder::new(&mut out, 85);
    e.set_progressive(progressive);
    if progressive {
        // Full-size chroma, so the coefficient bound below is exact (quality 85 would pick 4:2:0).
        e.set_sampling_factor(jpeg_encoder::SamplingFactor::F_1_1);
    }
    e.encode(&pattern(w, h, seed), w as u16, h as u16, jpeg_encoder::ColorType::Rgb).unwrap();
    out
}
