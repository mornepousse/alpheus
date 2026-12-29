//! The PNG writer of a capture: RGBA bytes in, PNG bytes out.
//!
//! Never: write a file (the caller saves or copies the bytes); keep a buffer after it returns.
//! See: docs/features/captures.md

use png::{BitDepth, ColorType, Compression, Encoder};

/// Why `encode_png` gave nothing: the bytes do not match the size, or the encoder refused.
#[derive(Debug, PartialEq, Eq)]
pub enum EncodeError {
    /// `rgba` is not `w * h * 4` bytes, or `w` or `h` is zero.
    Size,
    /// The encoder failed.
    Encoder,
}

impl std::fmt::Display for EncodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            EncodeError::Size => "image size",
            EncodeError::Encoder => "png encoder",
        })
    }
}

impl std::error::Error for EncodeError {}

/// `rgba` (row-major, four bytes a pixel) as a PNG of `w` by `h`.
pub fn encode_png(rgba: &[u8], w: u32, h: u32) -> Result<Vec<u8>, EncodeError> {
    let expected = (w as usize).checked_mul(h as usize).and_then(|n| n.checked_mul(4));
    if w == 0 || h == 0 || expected != Some(rgba.len()) {
        return Err(EncodeError::Size);
    }
    // Compressed data is rarely above the raw size: one allocation for the common case.
    let mut out = Vec::with_capacity(rgba.len() / 2 + 1024);
    let mut encoder = Encoder::new(&mut out, w, h);
    encoder.set_color(ColorType::Rgba);
    encoder.set_depth(BitDepth::Eight);
    encoder.set_compression(Compression::Fast);
    let mut writer = encoder.write_header().map_err(|_| EncodeError::Encoder)?;
    writer.write_image_data(rgba).map_err(|_| EncodeError::Encoder)?;
    writer.finish().map_err(|_| EncodeError::Encoder)?;
    Ok(out)
}
