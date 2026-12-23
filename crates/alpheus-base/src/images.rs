//! A folder's images by name: the wallpaper picker's listing and the name guard.
//!
//! Never: read a file's content, follow a folder, or log (a file name or the folder never reaches a log).

use crate::state_file::is_plain_name;
use std::path::{Path, PathBuf};

/// At most this many names listed: the level's bound (about 100 KB of names).
pub const MAX_FILES: usize = 2000;
/// The listed extensions, matched in any case.
pub const EXTENSIONS: [&str; 3] = ["png", "jpg", "jpeg"];

/// `dir` with a leading `~/` replaced by `home`; None unless the result is absolute (no home, a
/// relative home, `~user`, a relative `dir`): the folder is never relative to the daemon's. None
/// too for a home that is not UTF-8: `fill` puts the path in `then`'s argv as text, and the path
/// must reach that command unchanged.
pub fn resolve_dir(dir: &str, home: Option<&Path>) -> Option<PathBuf> {
    let path = match dir.strip_prefix("~/") {
        Some(rest) => home?.join(rest),
        None => PathBuf::from(dir),
    };
    (path.is_absolute() && path.to_str().is_some()).then_some(path)
}

/// Whether `name` ends in `.<extension>` of EXTENSIONS (any case), with something before the dot.
pub fn is_image_name(name: &str) -> bool {
    match name.rsplit_once('.') {
        Some((stem, ext)) => !stem.is_empty() && EXTENSIONS.iter().any(|e| e.eq_ignore_ascii_case(ext)),
        None => false,
    }
}

/// The folder's images by name, sorted; `cut` when there were more than the cap.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Listing {
    pub names: Vec<String>,
    pub cut: bool,
}

/// One `read_dir` of `dir`: the image names (`is_image_name`) of regular files and of links to
/// them, sorted, at most `cap`. A name that is not UTF-8, holds a control character or a line
/// separator (it would not show on one line) or an invisible formatting character (a bidirectional
/// override draws `evil\u{202E}gnp.exe.png` as another name) is skipped. Reading stops at the
/// `cap + 1`-th image: it only says the list was cut (which `cap` names are kept is then the
/// folder's order).
pub fn list(dir: &Path, cap: usize) -> std::io::Result<Listing> {
    let mut names = Vec::new();
    let mut cut = false;
    for entry in std::fs::read_dir(dir)? {
        let Ok(entry) = entry else { continue };
        let Ok(name) = entry.file_name().into_string() else { continue };
        if !is_plain_name(&name) || !is_image_name(&name) || name.contains(drawn_otherwise) {
            continue;
        }
        let file = match entry.file_type() {
            Ok(t) if t.is_file() => true,
            Ok(t) if t.is_symlink() => std::fs::metadata(entry.path()).is_ok_and(|m| m.is_file()),
            _ => false,
        };
        if !file {
            continue;
        }
        if names.len() == cap {
            cut = true;
            break;
        }
        names.push(name);
    }
    names.sort_unstable();
    Ok(Listing { names, cut })
}

/// Whether `c` would not draw as itself on one line: a control character, a line or paragraph
/// separator, or one of the invisible formatting characters (`text::invisible`).
fn drawn_otherwise(c: char) -> bool {
    c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') || crate::text::invisible(c)
}
