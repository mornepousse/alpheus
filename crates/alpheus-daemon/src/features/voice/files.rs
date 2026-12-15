//! The voice feature's private files, in `$XDG_RUNTIME_DIR/alpheus` (0600, through `state_file`):
//! the dictation's recording and transcript, the reading's `voice-<n>.wav`, and a fed engine's
//! folder `voice-reading/` (0700) with its WAVs.
//!
//! Never: keep one past its use; `remove_stale` clears what a killed daemon left, and only that.

use crate::state_file::{dir_is_ours, remove_private};
use std::path::{Path, PathBuf};

pub const DICTATION_WAV: &str = "dictation.wav";
pub const DICTATION_TXT: &str = "dictation.txt";

/// The reading's `n`th sentence, as the engine writes it.
#[allow(dead_code)] // the reading queue
pub fn voice_wav(n: usize) -> String {
    format!("voice-{n}.wav")
}

/// The folder of a fed engine's WAVs, one per reading.
pub const READING_DIR: &str = "voice-reading";

/// The reading's folder in `dir` (the private folder, checked), made 0700 with a leftover one
/// removed first; a link at the name is refused.
#[allow(dead_code)] // the reading queue's glue
pub fn make_reading_dir(dir: &Path) -> std::io::Result<PathBuf> {
    use std::os::unix::fs::DirBuilderExt;
    dir_is_ours(dir)?;
    let path = dir.join(READING_DIR);
    match std::fs::symlink_metadata(&path) {
        Ok(m) if m.file_type().is_symlink() => return Err(std::io::Error::other("a link where the reading folder goes")),
        Ok(_) => remove_reading_dir(dir),
        Err(_) => {}
    }
    std::fs::DirBuilder::new().mode(0o700).create(&path)?;
    Ok(path)
}

/// The reading's folder of `dir` removed with what it holds: each entry unlinked, never followed
/// (a subfolder is left, and then the folder), best effort. A link at the name is unlinked.
pub fn remove_reading_dir(dir: &Path) {
    let path = dir.join(READING_DIR);
    let Ok(meta) = std::fs::symlink_metadata(&path) else { return };
    if !meta.is_dir() {
        let _ = std::fs::remove_file(&path);
        return;
    }
    if let Ok(entries) = std::fs::read_dir(&path) {
        for entry in entries.flatten() {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    let _ = std::fs::remove_dir(&path);
}

/// The WAV an engine answered with, if it is a file of `folder` and nothing else: a trailing `\r`
/// dropped, one plain name joined to the folder (or that same path written whole), the parent
/// exactly the folder, the name not hidden, a regular non-empty file (never a link).
#[allow(dead_code)] // the reading queue's glue
pub fn answer_path(folder: &Path, line: &str) -> Option<PathBuf> {
    let line = line.strip_suffix('\r').unwrap_or(line);
    if line.is_empty() {
        return None;
    }
    let path = folder.join(line);
    let name = path.file_name()?.to_str()?;
    if path.parent() != Some(folder) || name.starts_with('.') || name == ".." {
        return None;
    }
    // Exactly the one name, or that name under the folder: `./x.wav` and `x.wav/` are not either.
    if line != name && Some(line) != folder.join(name).to_str() {
        return None;
    }
    let meta = std::fs::symlink_metadata(&path).ok()?;
    (meta.is_file() && meta.len() > 0).then_some(path)
}

/// Whether `name` is one of ours, or the writer's `.<name>.<pid>` of one.
fn is_ours(name: &str) -> bool {
    let name = match name.strip_prefix('.') {
        Some(hidden) => match hidden.rsplit_once('.') {
            Some((file, pid)) if !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit()) => file,
            _ => return false,
        },
        None => name,
    };
    let numbered = name
        .strip_prefix("voice-")
        .and_then(|r| r.strip_suffix(".wav"))
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    numbered || name == DICTATION_WAV || name == DICTATION_TXT
}

/// Clears what a daemon killed mid-reading or mid-dictation left in `dir` (the private folder),
/// best effort, never anything else, never a folder that is not ours.
pub fn remove_stale(dir: &Path) {
    if dir_is_ours(dir).is_err() {
        return;
    }
    remove_reading_dir(dir);
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if is_ours(&name) {
            let _ = remove_private(dir, &name);
        }
    }
}

#[cfg(test)]
mod tests;
