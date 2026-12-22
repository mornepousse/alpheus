//! The painter's test helper for the crates above: the PNG writer of the documentation's renders.
//! Behind `cfg(any(test, feature = "testing"))`: never in a binary.

use std::path::Path;

pub fn write_png(path: &Path, w: u32, h: u32, rgb: &[u8]) {
    let file = std::io::BufWriter::new(std::fs::File::create(path).expect("create the image"));
    let mut encoder = png::Encoder::new(file, w, h);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::High);
    encoder.write_header().expect("png header").write_image_data(rgb).expect("png data");
}
