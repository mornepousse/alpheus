//! The PNG decoder.

use crate::features::wallpaper::decode::format::Format;
use crate::features::wallpaper::decode::image::Image;
use crate::features::wallpaper::decode::refused::{MAX_DECODED, Refused, too_large};
use std::fs::File;
use std::io::BufReader;

pub(super) fn decode_png(reader: BufReader<File>) -> Result<Image, Refused> {
    use png::{ColorType, Transformations};
    let mut decoder = png::Decoder::new_with_limits(reader, png::Limits { bytes: MAX_DECODED });
    decoder.set_transformations(Transformations::EXPAND | Transformations::STRIP_16);
    let header = decoder.read_header_info().map_err(|_| Refused::NotAnImage)?;
    // Before any allocation: the header's size, and the bytes the decoded image will take
    // (a palette counts as RGBA, the widest it expands to).
    let channels: u64 = match header.color_type {
        ColorType::Grayscale => 1,
        ColorType::GrayscaleAlpha => 2,
        ColorType::Rgb => 3,
        ColorType::Rgba | ColorType::Indexed => 4,
    };
    too_large(header.width, header.height, channels)?;
    let mut reader = decoder.read_info().map_err(|_| Refused::NotAnImage)?;
    let wanted = reader.output_buffer_size().ok_or(Refused::TooLarge)?;
    if wanted > MAX_DECODED {
        return Err(Refused::TooLarge);
    }
    let (color, _) = reader.output_color_type();
    let format = match color {
        ColorType::Grayscale => Format::Gray,
        ColorType::GrayscaleAlpha => Format::GrayAlpha,
        ColorType::Rgb => Format::Rgb,
        ColorType::Rgba => Format::Rgba,
        ColorType::Indexed => return Err(Refused::Unsupported),
    };
    let mut data = vec![0u8; wanted];
    let frame = reader.next_frame(&mut data).map_err(|_| Refused::NotAnImage)?;
    data.truncate(frame.buffer_size());
    Ok(Image { size: (frame.width, frame.height), format, data })
}
