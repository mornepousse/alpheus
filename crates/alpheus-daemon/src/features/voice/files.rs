//! The voice feature's private files, in `$XDG_RUNTIME_DIR/alpheus` (0600, through `state_file`):
//! the dictation's recording and transcript, and the reading's `voice-<n>.wav`.
//!
//! Never: keep one past its use; `remove_stale` clears what a killed daemon left, and only that.

use crate::state_file::{dir_is_ours, remove_private};
use std::path::Path;

pub const DICTATION_WAV: &str = "dictation.wav";
pub const DICTATION_TXT: &str = "dictation.txt";

/// The reading's `n`th sentence, as the engine writes it.
#[allow(dead_code)] // the reading queue
pub fn voice_wav(n: usize) -> String {
    format!("voice-{n}.wav")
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
