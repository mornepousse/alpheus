//! Quick Look: what the preview pane shows for a recent file. An existing freedesktop thumbnail
//! (`$XDG_CACHE_HOME/thumbnails/{x-large,large,normal}/<md5 of the URI>.png`, decoded with the `png` crate the
//! daemon already has, never a new decoder), else the head of a text file. Nothing here makes a thumbnail.
//!
//! Everything read is bounded and untrusted: the thumbnail's size, dimensions and decoded bytes are
//! capped before anything is allocated, a cache that lies on or goes through a network mount is not
//! touched, a text head is read from a regular file only. A refusal is `Nothing`; no log carries a path.

use super::md5;
use super::recent::{read_mounts, through_remote};
use super::{FileKind, RecentFile};
use crate::features::launcher::model::Launcher;
use std::ffi::OsString;
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

/// A thumbnail file larger than this is not opened further.
pub const MAX_THUMB_FILE: u64 = 2 * 1024 * 1024;
/// The widest or tallest thumbnail drawn (the spec's `large` is 256).
pub const MAX_SIDE: u32 = 512;
/// What the decoder may hold: an RGBA `MAX_SIDE` square.
pub const MAX_DECODED: usize = 1024 * 1024;
/// How much of a text file is read.
pub const TEXT_HEAD: usize = 4096;

/// A decoded thumbnail: RGBA8, straight alpha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thumb {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreviewContent {
    Thumb(Thumb),
    Text(String),
    Nothing,
}

/// The preview of an open box: whether it is on, and the one file loaded (keyed by its path).
/// Dropped when it is turned off and with the box.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PreviewState {
    pub on: bool,
    pub loaded: Option<(String, PreviewContent)>,
}

/// Where the thumbnails are, and the mount table that says which paths are remote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewEnv {
    pub cache_home: PathBuf,
    pub mountinfo: PathBuf,
}

impl PreviewEnv {
    /// `$XDG_CACHE_HOME` (absolute) or `$HOME/.cache`; `None` when neither is known.
    pub fn from_env(var: impl Fn(&str) -> Option<OsString>) -> Option<PreviewEnv> {
        let cache_home = match var("XDG_CACHE_HOME").map(PathBuf::from).filter(|p| p.is_absolute()) {
            Some(p) => p,
            None => PathBuf::from(var("HOME").filter(|h| !h.is_empty())?).join(".cache"),
        };
        Some(PreviewEnv { cache_home, mountinfo: PathBuf::from("/proc/self/mountinfo") })
    }
}

/// What the pane shows for `file`: a thumbnail, a text head, or nothing.
pub fn load(file: &RecentFile, env: &PreviewEnv) -> PreviewContent {
    if file.kind == FileKind::Folder || file.missing {
        return PreviewContent::Nothing;
    }
    if let Some(t) = thumbnail(file, env) {
        return PreviewContent::Thumb(t);
    }
    text_head(file).map_or(PreviewContent::Nothing, PreviewContent::Text)
}

/// The thumbnail files that exist for `href`, largest size first (`x-large/`, `large/`, `normal/`).
fn candidates(href: &str, env: &PreviewEnv) -> Vec<PathBuf> {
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
fn thumbnail(file: &RecentFile, env: &PreviewEnv) -> Option<Thumb> {
    let mtime = match (file.remote, file.facts) {
        (true, _) => None,
        (false, Some(f)) => Some(f.mtime),
        (false, None) => return None,
    };
    let found = candidates(&file.href, env);
    if found.is_empty() {
        return None;
    }
    let mounts = read_mounts(&env.mountinfo).filter(|m| m.has_root())?;
    found.iter().find_map(|path| {
        // A cache behind a network mount (or a link into one) is never touched.
        if path.to_str().is_none_or(|p| through_remote(p, &mounts)) {
            return None;
        }
        decode_thumb(path, mtime)
    })
}

/// The regular file at `path`, at most `cap` bytes of it, or `None` when it is not one or cannot be
/// read. Opened without blocking, so a FIFO swapped in after the look cannot hang the loop.
fn read_regular(path: &Path, cap: usize) -> Option<Vec<u8>> {
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let file = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(cap as u64).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// A thumbnail PNG, or `None`: over `MAX_THUMB_FILE`, over `MAX_SIDE` on a side (read from the header,
/// before any pixel buffer), not stamped with `Thumb::MTime`, or stamped with another time than
/// `file_mtime` (`None` skips the comparison). Output is RGBA8, gray and palette expanded.
fn decode_thumb(path: &Path, file_mtime: Option<i64>) -> Option<Thumb> {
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

/// Whether `mime` is one whose bytes are text for the pane.
fn text_mime(mime: &str) -> bool {
    mime.starts_with("text/")
        || matches!(mime, "application/json" | "application/xml" | "application/x-shellscript" | "application/toml" | "application/x-toml")
}

/// The first `TEXT_HEAD` bytes of a local text file: refused with a NUL or invalid UTF-8; a cut inside
/// the last character drops that character. Tabs become four spaces.
fn text_head(file: &RecentFile) -> Option<String> {
    if file.remote || !text_mime(file.mime.as_deref()?) {
        return None;
    }
    let bytes = read_regular(Path::new(&file.path), TEXT_HEAD)?;
    if bytes.contains(&0) {
        return None;
    }
    let text = match std::str::from_utf8(&bytes) {
        Ok(t) => t,
        Err(e) if e.error_len().is_none() => std::str::from_utf8(bytes.get(..e.valid_up_to())?).ok()?,
        Err(_) => return None,
    };
    Some(text.replace('\t', "    "))
}

/// Before a draw: loads the file the model asks for (`preview_wants`), or frees the content of one
/// that is no longer the selection. Done on the key's own turn: the reads are capped and local.
pub fn sync(model: &mut Launcher, env: &PreviewEnv) {
    match model.preview_wants() {
        Some(i) => {
            let Some(file) = model.recent.as_ref().and_then(|r| r.get(i)) else { return };
            let (path, content) = (file.path.clone(), load(file, env));
            model.set_preview(path, content);
        }
        None => model.release_preview_content(),
    }
}

#[cfg(test)]
mod tests;
