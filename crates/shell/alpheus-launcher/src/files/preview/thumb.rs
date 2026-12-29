//! `Thumb`, a decoded freedesktop thumbnail.
//!
//! It holds which cache files exist for a file, the bounded decode and the stamp's check.

use super::preview_env::PreviewEnv;
use super::regular::read_regular;
use alpheus_launcher_kit::files::md5;
use alpheus_launcher_kit::files::recent::through_remote;
use alpheus_launcher_kit::files::recent_file::RecentFile;
use std::path::{Path, PathBuf};

/// A thumbnail file larger than this is not opened further.
pub const MAX_THUMB_FILE: u64 = 2 * 1024 * 1024;
/// The widest or tallest thumbnail drawn (the spec's `large` is 256).
pub const MAX_SIDE: u32 = 512;
/// What the decoder may hold: an RGBA `MAX_SIDE` square.
pub const MAX_DECODED: usize = 1024 * 1024;

/// A decoded thumbnail: RGBA8, straight alpha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thumb {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// The thumbnail files that exist for `href`, largest size first (`x-large/`, `large/`, `normal/`).
pub(super) fn candidates(href: &str, env: &PreviewEnv) -> Vec<PathBuf> {
    let name = format!("{}.png", md5::hex(&md5::md5(href.as_bytes())));
    ["x-large", "large", "normal"]
        .iter()
        .map(|size| env.cache_home.join("thumbnails").join(size).join(&name))
        .filter(|p| std::fs::symlink_metadata(p).is_ok())
        .collect()
}

/// `x-large/`, `large/` then `normal/`. A remote file's modification time is not known (it was never
/// `stat`ed), so the check is skipped for it; a local file without facts cannot be checked and gets
/// none. The mount table is read only once a candidate exists.
pub(super) fn thumbnail<'m>(
    file: &RecentFile,
    env: &PreviewEnv,
    mounts: &dyn Fn() -> Option<&'m alpheus_launcher_kit::files::mounts::Mounts>,
) -> Option<Thumb> {
    let mtime = match (file.remote, file.facts) {
        (true, _) => None,
        (false, Some(f)) => Some(f.mtime),
        (false, None) => return None,
    };
    let found = candidates(&file.href, env);
    if found.is_empty() {
        return None;
    }
    let mounts = mounts()?;
    found.iter().find_map(|path| {
        // A cache behind a network mount (or a link into one) is never touched.
        if path.to_str().is_none_or(|p| through_remote(p, mounts)) {
            return None;
        }
        decode_thumb(path, mtime)
    })
}

/// A thumbnail PNG, or `None`: over `MAX_THUMB_FILE`, over `MAX_SIDE` on a side (read from the header,
/// before any pixel buffer), not stamped with `Thumb::MTime`, or stamped with another time than
/// `file_mtime` (`None` skips the comparison). Output is RGBA8, gray and palette expanded.
pub(super) fn decode_thumb(path: &Path, file_mtime: Option<i64>) -> Option<Thumb> {
    let bytes = read_regular(path, usize::try_from(MAX_THUMB_FILE).ok()?.checked_add(1)?)?;
    if bytes.len() as u64 > MAX_THUMB_FILE {
        return None;
    }
    let mut decoder = png::Decoder::new_with_limits(std::io::Cursor::new(&bytes), png::Limits { bytes: MAX_DECODED });
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let (width, height) = (reader.info().width, reader.info().height);
    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
        return None;
    }
    let stamp = thumb_mtime(&bytes)?;
    if file_mtime.is_some_and(|m| m != stamp) {
        return None;
    }
    let mut buf = vec![0u8; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut buf).ok()?;
    let data = buf.get(..frame.buffer_size())?;
    let rgba = to_rgba(data, frame.color_type, width, height)?;
    Some(Thumb { width, height, rgba })
}

/// The `Thumb::MTime` of a PNG's `tEXt` chunks (the ones before the pixels), walked by hand: 8 bytes
/// of signature, then length, type, data and CRC per chunk. Anything odd ends the walk with `None`.
fn thumb_mtime(png: &[u8]) -> Option<i64> {
    let mut rest = png.get(8..)?;
    loop {
        let len = usize::try_from(u32::from_be_bytes(rest.get(..4)?.try_into().ok()?)).ok()?;
        let kind = rest.get(4..8)?;
        if matches!(kind, b"IDAT" | b"IEND") {
            return None;
        }
        let data = rest.get(8..8usize.checked_add(len)?)?;
        if kind == b"tEXt"
            && let Some(at) = data.iter().position(|b| *b == 0)
            && data.get(..at).is_some_and(|name| name == b"Thumb::MTime")
        {
            return std::str::from_utf8(data.get(at + 1..)?).ok()?.trim().parse().ok();
        }
        rest = rest.get(len.checked_add(12)?..)?;
    }
}

/// RGBA8 from the decoder's 8-bit output.
fn to_rgba(data: &[u8], color: png::ColorType, width: u32, height: u32) -> Option<Vec<u8>> {
    let pixels = (width as usize).checked_mul(height as usize)?;
    let mut out = Vec::with_capacity(pixels.checked_mul(4)?);
    match color {
        png::ColorType::Rgba => out.extend_from_slice(data.get(..pixels.checked_mul(4)?)?),
        png::ColorType::Rgb => {
            for [r, g, b] in data.get(..pixels.checked_mul(3)?)?.as_chunks::<3>().0 {
                out.extend_from_slice(&[*r, *g, *b, 255]);
            }
        }
        png::ColorType::Grayscale => {
            for g in data.get(..pixels)? {
                out.extend_from_slice(&[*g, *g, *g, 255]);
            }
        }
        png::ColorType::GrayscaleAlpha => {
            for [g, a] in data.get(..pixels.checked_mul(2)?)?.as_chunks::<2>().0 {
                out.extend_from_slice(&[*g, *g, *g, *a]);
            }
        }
        png::ColorType::Indexed => return None,
    }
    Some(out)
}
