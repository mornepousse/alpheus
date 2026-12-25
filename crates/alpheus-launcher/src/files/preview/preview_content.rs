//! `PreviewContent`, what the pane shows for a file.
//!
//! It is a thumbnail, a text head, nothing, or the wait for the loader.

use super::preview_env::PreviewEnv;
use super::regular::read_regular;
use super::thumb::{Thumb, thumbnail};
use alpheus_launcher_kit::files::file_kind::FileKind;
use alpheus_launcher_kit::files::recent::{read_mounts, through_remote};
use alpheus_launcher_kit::files::recent_file::RecentFile;
use std::cell::OnceCell;
use std::path::Path;

/// How much of a text file is read.
pub const TEXT_HEAD: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreviewContent {
    Thumb(Thumb),
    Text(String),
    Nothing,
    /// Asked of the loader and not back yet: the pane shows an ellipsis.
    Loading,
}

/// What the pane shows for `file`: a thumbnail, a text head, or nothing. The mount table is read
/// once, and only if a thumbnail exists or a text head is wanted.
pub fn load(file: &RecentFile, env: &PreviewEnv) -> PreviewContent {
    if file.kind == FileKind::Folder || file.missing {
        return PreviewContent::Nothing;
    }
    let cell = OnceCell::new();
    let mounts = || cell.get_or_init(|| read_mounts(&env.mountinfo).filter(|m| m.has_root())).as_ref();
    if let Some(t) = thumbnail(file, env, &mounts) {
        return PreviewContent::Thumb(t);
    }
    // The file may have moved behind a network mount since the scan: checked again here, and a
    // table that cannot be read counts as remote.
    if file.remote || mounts().is_none_or(|m| through_remote(&file.path, m)) {
        return PreviewContent::Nothing;
    }
    text_head(file).map_or(PreviewContent::Nothing, PreviewContent::Text)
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
