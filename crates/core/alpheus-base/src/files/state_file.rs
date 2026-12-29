//! The small files the daemon keeps, and the one hardened writer they share.
//!
//! The mode for the TUI (`$XDG_RUNTIME_DIR/alpheus/mode`),
//! do-not-disturb (`$XDG_STATE_HOME/alpheus/dnd`), the focus timer and the wallpaper's last name
//! (`$XDG_STATE_HOME/alpheus/wallpaper`), and the notepad's tab files (`rename_private` and
//! `rename_over_private` move them, the first never replacing). One hardened writer: an owner-only directory
//! (never a symlink, never open to others), a fresh temporary file never followed, renamed over the
//! old one, so a reader sees the old file or the new one, never half of one.
//!
//! Never:
//! - follow a link or write where someone else could: the directory is made owner-only and checked,
//!   and the temporary file is fresh and never followed;
//! - leave half a file behind: the rename is atomic, so a reader sees the old one or the new one;
//! - be bypassed: the notepad reaches the disk only through here
//!   (`notes_files_are_written_only_through_state_file`), and this file never panics
//!   (`the_notification_server_has_no_panicking_path` has it on its list);
//! - `fsync`: the rename is the guarantee, and a daemon that writes a note on every pause in the
//!   typing must not wait for a disk.
//!
//! See: docs/features/notes.md (what a failed save does), docs/features/notifications.md (the
//! do-not-disturb file and its three forms), docs/features/themes.md (the mode file the control
//! center reads), docs/decisions.md ("The do-not-disturb file holds one of three forms").

use alpheus_common::paths::euid;
use std::fs::{DirBuilder, OpenOptions};
use std::io;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::Path;

pub use alpheus_common::paths::dir_is_ours;

/// Do-not-disturb's file under the state directory: any file means on to
/// other readers (a session script reading the state); its text says whether it ends
/// (`until <unix>`) or came from a screen share (`sharing`). See docs/decisions.md, "The
/// do-not-disturb file holds one of three forms".
pub const DND_FILE: &str = "dnd";

/// The focus timer's file: one line, removed while the timer is idle.
pub const TIMER_FILE: &str = "timer";

/// The wallpaper picker's last choice: one name of `[wallpaper] dir`, re-applied at the daemon's start.
pub const WALLPAPER_FILE: &str = "wallpaper";

/// Bytes of the wallpaper file read: a name, far under it.
const WALLPAPER_READ_CAP: u64 = 4096;

/// Bytes of the file read: the longest form is `until <20 digits>\n`.
const DND_READ_CAP: u64 = 64;

/// Bytes of the timer file read: its longest line is under 100.
const TIMER_READ_CAP: u64 = 256;

/// What `read_private` found.
#[derive(Debug, PartialEq, Eq)]
pub enum PrivateRead {
    Absent,
    Bytes(Vec<u8>),
    /// More than the cap: its first `cap` bytes.
    TooLarge(Vec<u8>),
    NotOurs,
    Failed,
}

/// `name` is one plain file name: never empty, `.`, `..`, nor holding a `/` or a NUL.
fn plain(name: &str) -> io::Result<()> {
    if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\0']) {
        Err(io::Error::new(io::ErrorKind::InvalidInput, format!("{name:?} is not a plain file name")))
    } else {
        Ok(())
    }
}

/// `text` to `dir/name`. The directory is created owner-only (0700) when missing and refused when
/// it is a symlink, someone else's or open to others; the text goes to a fresh temporary file
/// `.<name>.<pid>` in it (a stale one removed first, never followed), then is renamed over the old
/// file. Err: the caller logs one line.
pub fn write_private(dir: &Path, name: &str, text: &[u8]) -> io::Result<()> {
    use std::io::Write;
    plain(name)?;
    dir_is_ours(dir)?;
    DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    dir_is_ours(dir)?;
    let tmp = dir.join(format!(".{name}.{}", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    let mut file = OpenOptions::new().write(true).create_new(true).custom_flags(libc::O_NOFOLLOW).mode(0o600).open(&tmp)?;
    let written = file.write_all(text);
    drop(file);
    written.and_then(|()| std::fs::rename(&tmp, dir.join(name))).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// `dir/name` removed; already gone (or no directory) is Ok. The directory must be ours, as for
/// writing.
pub fn remove_private(dir: &Path, name: &str) -> io::Result<()> {
    plain(name)?;
    dir_is_ours(dir)?;
    match std::fs::remove_file(dir.join(name)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

/// `dir/name` when it is a regular file of ours (never a link, a directory or someone else's);
/// `NotFound` when absent, `PermissionDenied` otherwise.
fn ours(dir: &Path, name: &str) -> io::Result<()> {
    let meta = std::fs::symlink_metadata(dir.join(name))?;
    if meta.is_file() && meta.uid() == euid() {
        Ok(())
    } else {
        Err(io::Error::new(io::ErrorKind::PermissionDenied, "not a regular file of ours"))
    }
}

/// `dir/from` moved to `dir/to`, never replacing: both are plain names in a directory that passes
/// `dir_is_ours`, and `from` is a regular file of ours (absent is `NotFound`, anything else
/// `PermissionDenied`). A hard link then an unlink: an existing `to` is `AlreadyExists` and nothing
/// moves, and a crash between the two leaves two names for one text (one inode, so a note can show
/// twice), never none: safe, nothing is lost.
pub fn rename_private(dir: &Path, from: &str, to: &str) -> io::Result<()> {
    plain(from)?;
    plain(to)?;
    dir_is_ours(dir)?;
    ours(dir, from)?;
    std::fs::hard_link(dir.join(from), dir.join(to))?;
    std::fs::remove_file(dir.join(from))
}

/// `dir/from` renamed over `dir/to`, which is replaced only when it is absent or a regular file of
/// ours: else `PermissionDenied` and both stay. The checks of `rename_private` apply to `from`.
pub fn rename_over_private(dir: &Path, from: &str, to: &str) -> io::Result<()> {
    plain(from)?;
    plain(to)?;
    dir_is_ours(dir)?;
    ours(dir, from)?;
    match ours(dir, to) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    std::fs::rename(dir.join(from), dir.join(to))
}

/// `dir/name` read as bytes, at most `cap`: a regular file of ours (never a symlink, a directory or
/// someone else's), in a directory that passes `dir_is_ours`, opened without following links and
/// without blocking. More than `cap` bytes is `TooLarge` with the first `cap`, a refused file or directory `NotOurs`, an
/// I/O error `Failed`. Nothing is logged here.
pub fn read_private(dir: &Path, name: &str, cap: u64) -> PrivateRead {
    use std::io::Read;
    if plain(name).is_err() || dir_is_ours(dir).is_err() {
        return PrivateRead::NotOurs;
    }
    let path = dir.join(name);
    match std::fs::symlink_metadata(&path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return PrivateRead::Absent,
        Err(_) => return PrivateRead::Failed,
        Ok(m) if !m.file_type().is_file() || m.uid() != euid() => return PrivateRead::NotOurs,
        Ok(_) => {}
    }
    let mut bytes = Vec::new();
    let read = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(&path)
        .and_then(|f| f.take(cap.saturating_add(1)).read_to_end(&mut bytes));
    match read {
        Err(_) => PrivateRead::Failed,
        Ok(_) if bytes.len() as u64 > cap => {
            bytes.truncate(cap as usize);
            PrivateRead::TooLarge(bytes)
        }
        Ok(_) => PrivateRead::Bytes(bytes),
    }
}

/// Do-not-disturb as saved: its text (at most 64 bytes, lossy UTF-8) for a regular file of ours at
/// `state_dir/dnd` (followed by nothing), in a directory that passes `dir_is_ours`, as for writing.
/// Absent, a symlink, a directory, someone else's: None (off); a directory not ours is logged (read
/// once, at startup). A file that cannot be read after those checks is `Some("")`: it exists, so on.
pub fn read_dnd(state_dir: &Path) -> Option<String> {
    use std::io::Read;
    if let Err(e) = dir_is_ours(state_dir) {
        crate::log::write(&format!("notifications: do-not-disturb read as off: {word}", word = crate::log::error_word(&e)));
        return None;
    }
    let path = state_dir.join(DND_FILE);
    if !std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_file() && m.uid() == euid()) {
        return None;
    }
    let mut text = Vec::new();
    let read = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(&path)
        .and_then(|f| f.take(DND_READ_CAP).read_to_end(&mut text));
    Some(if read.is_ok() { String::from_utf8_lossy(&text).into_owned() } else { String::new() })
}

/// Whether do-not-disturb is saved on (any file is "on").
#[cfg(test)]
pub fn dnd_on(state_dir: &Path) -> bool {
    read_dnd(state_dir).is_some()
}

/// Saves do-not-disturb: the text written (empty means on, untimed), None removes the file.
pub fn save_dnd(state_dir: &Path, text: Option<&str>) -> io::Result<()> {
    match text {
        Some(t) => write_private(state_dir, DND_FILE, t.as_bytes()),
        None => remove_private(state_dir, DND_FILE),
    }
}

/// The focus timer as saved: its text for a regular file of ours at `state_dir/timer` (followed by
/// nothing), in a directory that passes `dir_is_ours`. Absent, a symlink, a directory, someone
/// else's or a directory not ours: None. At most `TIMER_READ_CAP` bytes are read: a longer file,
/// or one that cannot be read, is `Some("")`, which the model refuses (the file is then dropped).
pub fn read_timer(state_dir: &Path) -> Option<String> {
    use std::io::Read;
    if dir_is_ours(state_dir).is_err() {
        crate::log::write("timer: state directory refused, read as idle");
        return None;
    }
    let path = state_dir.join(TIMER_FILE);
    if !std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_file() && m.uid() == euid()) {
        return None;
    }
    let mut text = Vec::new();
    let read = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(&path)
        .and_then(|f| f.take(TIMER_READ_CAP + 1).read_to_end(&mut text));
    Some(if read.is_ok() && text.len() as u64 <= TIMER_READ_CAP { String::from_utf8_lossy(&text).into_owned() } else { String::new() })
}

/// Saves the focus timer: the text written, None removes the file.
pub fn save_timer(state_dir: &Path, text: Option<&str>) -> io::Result<()> {
    match text {
        Some(t) => write_private(state_dir, TIMER_FILE, t.as_bytes()),
        None => remove_private(state_dir, TIMER_FILE),
    }
}

/// Whether `name` names an entry of the folder itself: not empty, no `/`, no NUL, not `.` or `..`.
/// A remembered or chosen name passes this before it is joined to the folder.
pub fn is_plain_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\0'])
}

/// The wallpaper's remembered name: the file's text without its final newline, when it is a plain
/// name (`is_plain_name`: no `/`, never `.` or `..`) of valid UTF-8 within
/// `WALLPAPER_READ_CAP`, read through `read_private` (a regular file of ours, never a link). Any
/// other case is None: nothing is re-applied. Only the newline is taken off, so a name that starts
/// or ends with a space comes back as it was written.
pub fn read_wallpaper(state_dir: &Path) -> Option<String> {
    let PrivateRead::Bytes(bytes) = read_private(state_dir, WALLPAPER_FILE, WALLPAPER_READ_CAP) else { return None };
    let text = String::from_utf8(bytes).ok()?;
    let name = text.strip_suffix('\n').unwrap_or(&text);
    is_plain_name(name).then(|| name.to_string())
}

/// Saves the wallpaper's name, one line; a name that is not plain is refused (never written).
pub fn save_wallpaper(state_dir: &Path, name: &str) -> io::Result<()> {
    plain(name)?;
    write_private(state_dir, WALLPAPER_FILE, format!("{name}\n").as_bytes())
}
