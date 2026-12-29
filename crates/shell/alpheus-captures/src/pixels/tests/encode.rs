//! Tests of the PNG writer (`encode.rs`): a small image there and back, and a wrong size refused.

use crate::pixels::encode::{EncodeError, encode_png};
use png::ColorType;

/// Decodes with the same crate, to RGBA.
fn decode(png: &[u8]) -> (u32, u32, Vec<u8>) {
    let mut reader = png::Decoder::new(std::io::Cursor::new(png)).read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    assert_eq!(info.color_type, ColorType::Rgba);
    buf.truncate(info.buffer_size());
    (info.width, info.height, buf)
}

#[test]
fn encode_png_round_trips_a_small_image() {
    let (w, h) = (3, 2);
    let rgba: Vec<u8> = (0..w * h * 4).map(|i| (i * 7 + 3) as u8).collect();
    let png = encode_png(&rgba, w, h).unwrap();
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(decode(&png), (w, h, rgba));
}

#[test]
fn a_wrong_size_is_refused() {
    assert_eq!(encode_png(&[0; 15], 2, 2), Err(EncodeError::Size));
    assert_eq!(encode_png(&[], 0, 0), Err(EncodeError::Size));
    assert_eq!(encode_png(&[0; 16], 2, 2).map(|_| ()), Ok(()));
}
