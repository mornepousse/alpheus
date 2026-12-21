//! The wallpaper's decoder: a PNG or JPEG file to one XRGB8888 frame per buffer size, cover-and-crop.
//!
//! Never: allocate before the header is checked or exceed `MAX_DECODED`; run on the loop's thread; log.
//! See: docs/features/wallpaper.md ("How it is built")

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek};
use std::path::Path;

/// Physical buffer pixels, width then height.
pub type Size = (u32, u32);
/// A header wider or taller than this is refused before anything is allocated.
pub const MAX_SIDE: u32 = 16384;
/// The decoded image's most bytes (also given to both decoders).
pub const MAX_DECODED: usize = 64 << 20;

/// A progressive JPEG's coefficient planes (full resolution whatever the IDCT scale, 2 bytes per
/// coefficient, every component) are held to this many bytes: jpeg-decoder allocates them whole.
pub const MAX_COEFFICIENTS: usize = 32 << 20;

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

/// Why a file gives no wallpaper (a fixed word for the caller's log).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    Unreadable,
    NotAFile,
    TooLarge,
    NotAnImage,
    Unsupported,
}

/// The samples of a decoded pixel, 8 bits each, interleaved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Gray,
    GrayAlpha,
    Rgb,
    Rgba,
    /// Plain ink, 0 = no ink, 255 = full (jpeg-decoder undoes Adobe's inversion itself).
    Cmyk,
}

impl Format {
    fn channels(self) -> usize {
        match self {
            Format::Gray => 1,
            Format::GrayAlpha => 2,
            Format::Rgb => 3,
            Format::Rgba | Format::Cmyk => 4,
        }
    }
}

pub struct Image {
    pub size: Size,
    pub format: Format,
    pub data: Vec<u8>,
}

/// The smallest source size that still covers every size of `sizes` (cover = scale to fill, crop),
/// never more than the source. The source itself for no size.
pub fn cover_request(source: Size, sizes: &[Size]) -> Size {
    let (sw, sh) = (u64::from(source.0.max(1)), u64::from(source.1.max(1)));
    let mut need = (0u64, 0u64);
    for &(dw, dh) in sizes {
        let (dw, dh) = (u64::from(dw), u64::from(dh));
        // The binding axis is the one whose ratio to the source is larger.
        let (w, h) = if dw * sh >= dh * sw { (dw, (sh * dw).div_ceil(sw)) } else { ((sw * dh).div_ceil(sh), dh) };
        need = (need.0.max(w), need.1.max(h));
    }
    if sizes.is_empty() {
        return source;
    }
    (u32::try_from(need.0.min(sw)).unwrap_or(source.0), u32::try_from(need.1.min(sh)).unwrap_or(source.1))
}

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

/// One source pixel as `[r, g, b]`, alpha blended over `under`.
fn blended(image: &Image, x: usize, y: usize, under: [u32; 3]) -> [u32; 3] {
    let ch = image.format.channels();
    let at = (y * image.size.0 as usize + x) * ch;
    let Some(p) = image.data.get(at..at + ch) else { return under };
    let s = |i: usize| u32::from(p.get(i).copied().unwrap_or(0));
    let (rgb, alpha) = match image.format {
        Format::Gray => ([s(0); 3], 255),
        Format::GrayAlpha => ([s(0); 3], s(1)),
        Format::Rgb => ([s(0), s(1), s(2)], 255),
        Format::Rgba => ([s(0), s(1), s(2)], s(3)),
        Format::Cmyk => {
            let key = 255 - s(3);
            ([(255 - s(0)) * key / 255, (255 - s(1)) * key / 255, (255 - s(2)) * key / 255], 255)
        }
    };
    if alpha == 255 {
        return rgb;
    }
    let mix = |c: u32, u: u32| (c * alpha + u * (255 - alpha) + 127) / 255;
    let ([r, g, b], [ur, ug, ub]) = (rgb, under);
    [mix(r, ur), mix(g, ug), mix(b, ub)]
}

/// For each destination index, the two source indexes around its centre and the weight (0..256)
/// of the second.
fn taps(len: u32, source: u32, scale: f32, offset: f32) -> Vec<(usize, usize, u32)> {
    let last = source.saturating_sub(1) as f32;
    (0..len)
        .map(|d| {
            let at = ((d as f32 + 0.5) / scale + offset - 0.5).clamp(0.0, last);
            let i0 = at.floor();
            let weight = ((at - i0) * 256.0) as u32;
            (i0 as usize, (i0 as usize + 1).min(last as usize), weight.min(255))
        })
        .collect()
}

/// What `decode` hands each frame to: the size and a `fill` that writes the frame into the
/// buffer it is given; false stops the decode.
pub type Deliver<'a> = dyn FnMut(Size, &dyn Fn(&mut [u8])) -> bool + 'a;

/// One XRGB8888 frame (little-endian B,G,R,X; `w * h * 4` bytes), cover-and-crop, centred,
/// bilinear, alpha blended over `under` (0x00RRGGBB).
#[cfg(test)]
pub fn cover(image: &Image, size: Size, under: u32) -> Vec<u8> {
    let mut out = vec![0; size.0 as usize * size.1 as usize * 4];
    cover_into(image, size, under, &mut out);
    out
}

/// `cover` written into `out` (`w * h * 4` bytes), which may be the shm pool itself: the frame
/// is made once, where the compositor reads it. A shorter `out` is filled as far as it goes.
fn cover_into(image: &Image, size: Size, under: u32, out: &mut [u8]) {
    let (dw, dh) = size;
    let base = [(under >> 16) & 255, (under >> 8) & 255, under & 255];
    let mut pixels = out.as_chunks_mut::<4>().0.iter_mut();
    let (sw, sh) = image.size;
    if sw == 0 || sh == 0 {
        let [r, g, b] = base;
        pixels.for_each(|p| *p = [b as u8, g as u8, r as u8, 0]);
        return;
    }
    let scale = (dw as f32 / sw as f32).max(dh as f32 / sh as f32);
    let ox = (sw as f32 - dw as f32 / scale) / 2.0;
    let oy = (sh as f32 - dh as f32 / scale) / 2.0;
    let cols = taps(dw, sw, scale, ox);
    for (y0, y1, wy) in taps(dh, sh, scale, oy) {
        for &(x0, x1, wx) in &cols {
            let rgb = if wx == 0 && wy == 0 {
                blended(image, x0, y0, base)
            } else {
                let (a, b) = (blended(image, x0, y0, base), blended(image, x1, y0, base));
                let (c, d) = (blended(image, x0, y1, base), blended(image, x1, y1, base));
                let mut rgb = [0u32; 3];
                for (i, v) in rgb.iter_mut().enumerate() {
                    let g = |p: [u32; 3]| p.get(i).copied().unwrap_or(0);
                    let top = g(a) * (256 - wx) + g(b) * wx;
                    let bottom = g(c) * (256 - wx) + g(d) * wx;
                    *v = (top * (256 - wy) + bottom * wy + 32768) >> 16;
                }
                rgb
            };
            let [r, g, b] = rgb;
            let Some(p) = pixels.next() else { return };
            *p = [b as u8, g as u8, r as u8, 0];
        }
    }
}

/// Opens `path` (regular file only, checked on the opened descriptor), decodes by content
/// (PNG or JPEG signature, not by extension), then calls `deliver` once per size of `sizes`,
/// in order, one frame at a time; `deliver` gets the size and a `fill` that writes the frame
/// into the buffer it passes (the shm pool), and returns false to stop at once (stale). The
/// image is dropped before returning.
pub fn decode(path: &Path, sizes: &[Size], under: u32, deliver: &mut Deliver) -> Result<(), Refused> {
    // A FIFO or a device would block `open` for ever. `metadata` follows links and never blocks;
    // `libc::` stays out of this module, so no `O_NONBLOCK`: a swap between this check and the
    // open is the residual risk, closed by the opened file's own check below (a swapped-in FIFO
    // would still block the open, once, in that instant only).
    if !std::fs::metadata(path).map_err(|_| Refused::Unreadable)?.is_file() {
        return Err(Refused::NotAFile);
    }
    let file = File::open(path).map_err(|_| Refused::Unreadable)?;
    if !file.metadata().map_err(|_| Refused::Unreadable)?.is_file() {
        return Err(Refused::NotAFile);
    }
    let mut reader = BufReader::new(file);
    let head = reader.fill_buf().map_err(|_| Refused::Unreadable)?;
    let image = if head.starts_with(&PNG_SIGNATURE) {
        decode_png(reader)?
    } else if head.starts_with(&[0xff, 0xd8]) {
        decode_jpeg(reader, sizes)?
    } else {
        return Err(Refused::NotAnImage);
    };
    for &size in sizes {
        // One frame lives at a time: the previous one was handed over (and freed) by `deliver`.
        if !deliver(size, &|out| cover_into(&image, size, under, out)) {
            break;
        }
    }
    Ok(())
}

fn decode_png(reader: BufReader<File>) -> Result<Image, Refused> {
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

fn decode_jpeg(mut reader: BufReader<File>, sizes: &[Size]) -> Result<Image, Refused> {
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

/// Most segments walked before the frame header: a file with more is counted conservatively.
const MAX_SEGMENTS: usize = 64;

/// The `(horizontal, vertical)` sampling factors of the components in the first frame header
/// (SOF0, SOF1 or SOF2) and their count, walking the markers by length. `None` on anything odd:
/// no SOI, a scan before the frame, a truncated header, a factor outside 1..=4, more than 4
/// components. The reader is left wherever the walk ended.
fn frame_sampling<R: Read + Seek>(r: &mut R) -> Option<([(u8, u8); 4], usize)> {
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
fn coefficient_bytes(size: Size, factors: Option<&[(u8, u8)]>, channels: usize) -> u64 {
    let full = [(1u8, 1u8); 4];
    let factors = factors.filter(|f| f.len() == channels).or(full.get(..channels.min(4))).unwrap_or(&[]);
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

/// `TooLarge` when a side exceeds `MAX_SIDE` or `width * height * channels` exceeds `MAX_DECODED`.
fn too_large(width: u32, height: u32, channels: u64) -> Result<(), Refused> {
    let bytes = u64::from(width) * u64::from(height) * channels;
    if width > MAX_SIDE || height > MAX_SIDE || bytes > MAX_DECODED as u64 {
        return Err(Refused::TooLarge);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
