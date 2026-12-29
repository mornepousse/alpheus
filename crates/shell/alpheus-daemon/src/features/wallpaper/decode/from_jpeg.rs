//! The JPEG decoder: the scaled decode and the bound on a progressive file's coefficient planes.

use crate::features::wallpaper::decode::format::Format;
use crate::features::wallpaper::decode::image::{Image, cover_request};
use crate::features::wallpaper::decode::refused::{MAX_DECODED, Refused, too_large};
use crate::features::wallpaper::decode::size::Size;
use std::fs::File;
use std::io::{BufReader, Read, Seek};

/// A progressive JPEG's coefficient planes (full resolution whatever the IDCT scale, 2 bytes per
/// coefficient, every component) are held to this many bytes: jpeg-decoder allocates them whole.
pub const MAX_COEFFICIENTS: usize = 32 << 20;

/// Most segments walked before the frame header: a file with more is counted conservatively.
pub(super) const MAX_SEGMENTS: usize = 64;

/// The size a JPEG is decoded at: the smallest IDCT scale (1/8, 1/4, 1/2, 1) that still covers
/// every size of `sizes`. jpeg-decoder's own `choose_idct_size` (idct.rs) accepts a scale when
/// either axis reaches the request, so for tiny dimensions it may pick a smaller one than this:
/// only the sharpness differs, `cover` scales whatever size comes back.
pub(crate) fn jpeg_target(source: Size, sizes: &[Size]) -> (u16, u16) {
    let (rw, rh) = cover_request(source, sizes);
    let fit = |v: u32| u16::try_from(v).unwrap_or(u16::MAX);
    for eighths in [1u32, 2, 4] {
        let (w, h) = ((source.0 * eighths).div_ceil(8), (source.1 * eighths).div_ceil(8));
        if w >= rw && h >= rh {
            return (fit(w), fit(h));
        }
    }
    (fit(source.0), fit(source.1))
}

pub(super) fn decode_jpeg(mut reader: BufReader<File>, sizes: &[Size]) -> Result<Image, Refused> {
    use jpeg_decoder::PixelFormat;
    let factors = frame_sampling(&mut reader);
    reader.rewind().map_err(|_| Refused::Unreadable)?;
    let refused = |e: jpeg_decoder::Error| match e {
        jpeg_decoder::Error::Unsupported(_) => Refused::Unsupported,
        _ => Refused::NotAnImage,
    };
    let mut decoder = jpeg_decoder::Decoder::new(reader);
    decoder.set_max_decoding_buffer_size(MAX_DECODED);
    decoder.read_info().map_err(refused)?;
    let info = decoder.info().ok_or(Refused::NotAnImage)?;
    let (format, channels) = match info.pixel_format {
        PixelFormat::L8 => (Format::Gray, 1),
        PixelFormat::RGB24 => (Format::Rgb, 3),
        PixelFormat::CMYK32 => (Format::Cmyk, 4),
        PixelFormat::L16 => return Err(Refused::Unsupported),
    };
    let source = (u32::from(info.width), u32::from(info.height));
    too_large(source.0, source.1, 1)?;
    if info.coding_process == jpeg_decoder::CodingProcess::DctProgressive {
        // The planes are sized by each component's sampling factors (read from the frame header);
        // on any doubt about the header, every component counts at full size.
        let bytes = coefficient_bytes(source, factors.as_ref().and_then(|(f, n)| f.get(..*n)), channels as usize);
        if bytes > MAX_COEFFICIENTS as u64 {
            return Err(Refused::TooLarge);
        }
    }
    let (tw, th) = jpeg_target(source, sizes);
    let (w, h) = decoder.scale(tw, th).map_err(refused)?;
    too_large(u32::from(w), u32::from(h), channels)?;
    let data = decoder.decode().map_err(refused)?;
    Ok(Image { size: (u32::from(w), u32::from(h)), format, data })
}

/// The `(horizontal, vertical)` sampling factors of the components in the first frame header
/// (SOF0, SOF1 or SOF2) and their count, walking the markers by length. `None` on anything odd:
/// no SOI, a scan before the frame, a truncated header, a factor outside 1..=4, more than 4
/// components. The reader is left wherever the walk ended.
pub(super) fn frame_sampling<R: Read + Seek>(r: &mut R) -> Option<([(u8, u8); 4], usize)> {
    let mut two = [0u8; 2];
    r.read_exact(&mut two).ok()?;
    if two != [0xff, 0xd8] {
        return None;
    }
    for _ in 0..MAX_SEGMENTS {
        let mut byte = [0u8; 1];
        r.read_exact(&mut byte).ok()?;
        if byte != [0xff] {
            return None;
        }
        // Fill bytes (0xff) may repeat before the marker code.
        let mut code = 0xff;
        for _ in 0..MAX_SEGMENTS {
            if code != 0xff {
                break;
            }
            r.read_exact(&mut byte).ok()?;
            code = u8::from_be_bytes(byte);
        }
        match code {
            0x00 | 0xff | 0xda => return None,
            0x01 | 0xd0..=0xd8 => continue,
            0xc0..=0xc2 => {
                r.read_exact(&mut two).ok()?;
                let length = usize::from(u16::from_be_bytes(two));
                // length, precision, height, width, Nf, then three bytes per component.
                let mut head = [0u8; 6];
                r.read_exact(&mut head).ok()?;
                let count = usize::from(*head.last()?);
                if !(1..=4).contains(&count) || length != 8 + 3 * count {
                    return None;
                }
                let mut specs = [0u8; 12];
                let specs = specs.get_mut(..3 * count)?;
                r.read_exact(specs).ok()?;
                let mut out = [(0, 0); 4];
                let (chunks, _) = specs.as_chunks::<3>();
                for (slot, [_, packed, _]) in out.iter_mut().zip(chunks) {
                    let packed = *packed;
                    *slot = (packed >> 4, packed & 15);
                    if !(1..=4).contains(&slot.0) || !(1..=4).contains(&slot.1) {
                        return None;
                    }
                }
                return Some((out, count));
            }
            _ => {
                r.read_exact(&mut two).ok()?;
                let skip = i64::from(u16::from_be_bytes(two)).checked_sub(2).filter(|n| *n >= 0)?;
                r.seek_relative(skip).ok()?;
            }
        }
    }
    None
}

/// Bytes of the coefficient planes jpeg-decoder allocates for a progressive frame of `size`:
/// per component `ceil(w / (8 Hmax)) * Hi` by `ceil(h / (8 Vmax)) * Vi` blocks (its `block_size`,
/// MCU padding included) of 64 two-byte coefficients. Without factors (`None`, or a count that
/// is not `channels`), every component counts at full size.
pub(super) fn coefficient_bytes(size: Size, factors: Option<&[(u8, u8)]>, channels: usize) -> u64 {
    let full = [(1u8, 1u8); 4];
    let factors = factors.filter(|f| f.len() == channels).or_else(|| full.get(..channels.min(4))).unwrap_or(&[]);
    let hmax = u64::from(factors.iter().map(|f| f.0).max().unwrap_or(1));
    let vmax = u64::from(factors.iter().map(|f| f.1).max().unwrap_or(1));
    factors
        .iter()
        .map(|&(h, v)| {
            let across = u64::from(size.0).div_ceil(8 * hmax) * u64::from(h);
            let down = u64::from(size.1).div_ceil(8 * vmax) * u64::from(v);
            across * down * 64 * 2
        })
        .sum()
}
