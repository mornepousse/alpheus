//! The wallpaper's decoder: a PNG or JPEG file to one XRGB8888 frame per buffer size, cover-and-crop.
//!
//! Never: allocate before the header is checked or exceed `MAX_DECODED`; run on the loop's thread; log.
//! See: docs/features/wallpaper.md ("How it is built")

pub(super) mod format;
pub(super) mod from_jpeg;
pub(super) mod from_png;
pub(super) mod image;
pub(super) mod refused;
pub(super) mod size;

use crate::features::wallpaper::decode::from_jpeg::decode_jpeg;
use crate::features::wallpaper::decode::from_png::decode_png;
use crate::features::wallpaper::decode::image::cover_into;
use crate::features::wallpaper::decode::refused::Refused;
use crate::features::wallpaper::decode::size::Size;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

/// What `decode` hands each frame to: the size and a `fill` that writes the frame into the
/// buffer it is given; false stops the decode.
pub type Deliver<'a> = dyn FnMut(Size, &dyn Fn(&mut [u8])) -> bool + 'a;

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

#[cfg(test)]
mod tests;
