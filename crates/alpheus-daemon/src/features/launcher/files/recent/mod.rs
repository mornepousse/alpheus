//! The scan thread's read of the recent files: the xbel (bounded), the mount table, and one `stat` per
//! local entry. Runs only at an open of the app launcher; nothing is kept between opens.
//!
//! Log words are fixed: no path, no file name.

use super::mounts;
use super::xbel::{self, MAX_XBEL};
use super::{FileFacts, FileKind, RecentFile};
use alpheus_base::log::write as log;
use std::ffi::OsString;
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// `/proc/self/mountinfo` is read through this cap; a table that reaches it may have lost its late
/// lines and counts as unknown.
const MAX_MOUNTINFO: u64 = 8 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentPlan {
    pub xbel: PathBuf,
    pub mountinfo: PathBuf,
    pub limit: usize,
}

impl RecentPlan {
    /// `$XDG_DATA_HOME` (absolute) or `$HOME/.local/share`, then `recently-used.xbel`. `None` when
    /// `limit` is 0 or no base directory is known.
    pub fn from_env(var: impl Fn(&str) -> Option<OsString>, limit: usize) -> Option<RecentPlan> {
        if limit == 0 {
            return None;
        }
        let absolute = |p: PathBuf| p.is_absolute().then_some(p);
        let base = var("XDG_DATA_HOME")
            .map(PathBuf::from)
            .and_then(absolute)
            .or_else(|| var("HOME").map(|h| PathBuf::from(h).join(".local/share")).and_then(absolute))?;
        Some(RecentPlan { xbel: base.join("recently-used.xbel"), mountinfo: PathBuf::from("/proc/self/mountinfo"), limit })
    }
}

/// What `stat` found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stat {
    Present(FileFacts),
    /// Not there: the file, or a folder above it, does not exist.
    Missing,
    /// Something else went wrong (a folder one cannot enter, an I/O error): nothing is known, so
    /// the entry is neither dimmed as missing nor given facts.
    Unknown,
}

/// `std::fs::metadata` (follows links: a link to a folder is a folder); only `NotFound` and
/// `NotADirectory` say the file is missing.
pub fn stat_real(path: &Path) -> Stat {
    use std::io::ErrorKind::{NotADirectory, NotFound};
    match std::fs::metadata(path) {
        Ok(m) => Stat::Present(FileFacts { size: m.len(), mtime: m.mtime() }),
        Err(e) if matches!(e.kind(), NotFound | NotADirectory) => Stat::Missing,
        Err(_) => Stat::Unknown,
    }
}

/// The plan's entries, newest first. Nothing at all when the mount table cannot be trusted or the
/// xbel is on a network mount; a remote entry is never passed to `stat`. The xbel's bytes are
/// dropped before this returns.
pub fn read(plan: &RecentPlan, stat: &dyn Fn(&Path) -> Stat) -> Vec<RecentFile> {
    // The mount table first: without a usable one nothing is known to be local, and the xbel itself
    // (a link from `~/.local/share` into a network mount, say) could be on a hung mount. Not read.
    let Some(mounts) = read_mounts(&plan.mountinfo).filter(mounts::Mounts::has_root) else {
        log("launcher files: unreadable");
        return Vec::new();
    };
    if plan.xbel.to_str().is_none_or(|x| through_remote(x, &mounts)) {
        return Vec::new();
    }
    let Some(bytes) = read_xbel(&plan.xbel) else { return Vec::new() };
    let marks = xbel::parse(&bytes, plan.limit);
    drop(bytes);
    marks
        .into_iter()
        .map(|b| {
            let remote = through_remote(&b.path, &mounts);
            let found = if remote { None } else { Some(stat(Path::new(&b.path))) };
            RecentFile {
                path: b.path,
                href: b.href,
                recency: b.recency,
                kind: if b.folder { FileKind::Folder } else { FileKind::File },
                mime: b.mime,
                remote,
                missing: found == Some(Stat::Missing),
                facts: match found {
                    Some(Stat::Present(f)) => Some(f),
                    _ => None,
                },
            }
        })
        .collect()
}

/// The most links followed while resolving one path; a longer chain, or a loop, counts as remote.
const MAX_LINKS: usize = 40;

/// Whether `path`, resolved link by link, sits on or goes through a network, FUSE or automount
/// mount. It is walked component by component from `/`: each component's own path is checked against
/// the mount table before the component is looked at (`symlink_metadata`, which never follows), so
/// nothing under a remote mount is touched, whatever the links lead to. A mount point met on the way
/// makes the entry remote even when a local mount lies deeper (the way in would have crossed the
/// remote one). A step that is not UTF-8 counts as remote (the mount table is text, and nothing
/// can be said of it), and so do too many links; a step that cannot be resolved (it is not there) is
/// left to the `stat`, which then says missing.
pub(super) fn through_remote(path: &str, mounts: &mounts::Mounts) -> bool {
    let mut cur = PathBuf::from("/");
    let mut pending: Vec<OsString> = Path::new(path).components().rev().map(|c| c.as_os_str().to_owned()).collect();
    let mut links = 0;
    while let Some(part) = pending.pop() {
        match part.to_str() {
            Some("/" | ".") => continue,
            Some("..") => {
                cur.pop();
                continue;
            }
            _ => {}
        }
        let next = cur.join(&part);
        if next.to_str().is_none_or(|n| mounts.is_remote(n)) {
            return true;
        }
        match std::fs::symlink_metadata(&next) {
            Ok(m) if m.file_type().is_symlink() => {
                links += 1;
                let Ok(target) = std::fs::read_link(&next) else { return links > MAX_LINKS };
                if links > MAX_LINKS {
                    return true;
                }
                if target.is_absolute() {
                    cur = PathBuf::from("/");
                }
                pending.extend(target.components().rev().map(|c| c.as_os_str().to_owned()));
            }
            Ok(_) => cur = next,
            Err(_) => return false,
        }
    }
    false
}

/// The xbel's bytes: absent gives none with no log, an oversized or unreadable one gives none and a
/// fixed word.
fn read_xbel(path: &Path) -> Option<Vec<u8>> {
    // Looked at before it is opened: opening a FIFO would block the scan thread.
    match std::fs::metadata(path) {
        Ok(m) if m.is_file() => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        _ => {
            log("launcher files: unreadable");
            return None;
        }
    }
    let file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(_) => {
            log("launcher files: unreadable");
            return None;
        }
    };
    match file.metadata() {
        Ok(m) if m.len() > MAX_XBEL => {
            log("launcher files: too large");
            return None;
        }
        Ok(_) => {}
        Err(_) => {
            log("launcher files: unreadable");
            return None;
        }
    }
    let mut bytes = Vec::new();
    if file.take(MAX_XBEL).read_to_end(&mut bytes).is_err() {
        log("launcher files: unreadable");
        return None;
    }
    Some(bytes)
}

/// The mount table, read as bytes and parsed lossily; `None` when it cannot be read at all or was
/// cut at the cap.
pub(super) fn read_mounts(path: &Path) -> Option<mounts::Mounts> {
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.take(MAX_MOUNTINFO + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= MAX_MOUNTINFO).then(|| mounts::parse(&String::from_utf8_lossy(&bytes)))
}

#[cfg(test)]
mod tests;
