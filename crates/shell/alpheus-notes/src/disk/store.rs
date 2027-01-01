//! The notes files (one per tab), read when a tab shows and written after a pause in typing.
//!
//! Never: log (the note is private), panic, or overwrite a file that is not ours or too big.
//! See: docs/features/notes.md

use crate::edit::refusal::Refusal;
use crate::tabs::files::{CLOSED, CURRENT, MAX_TABS, PINS, file_of};
use crate::tabs::name::START_BYTES;
use crate::text::clean::clean;
use crate::text::pad::CAP;
use alpheus_base::files::state_file::{PrivateRead, read_private, remove_private, rename_over_private, rename_private, write_private};
use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

/// Quiet time after the last edit before the pad is saved.
pub const SAVE_AFTER: Duration = Duration::from_secs(2);

#[derive(Debug, PartialEq, Eq)]
pub enum Loaded {
    /// The text, which `clean` leaves as is; an absent file is an empty pad.
    Text(String),
    /// Read only: why, and what is shown (cleaned, at most `CAP` bytes; empty for a file not ours
    /// or unreadable).
    Refused(Refusal, String),
}

/// The tab file `file` under `state_dir`, as a pad's text or the reason it stays read only.
pub fn load(state_dir: &Path, file: &str) -> Loaded {
    match read_private(state_dir, file, CAP as u64) {
        PrivateRead::Absent => Loaded::Text(String::new()),
        PrivateRead::TooLarge(start) => Loaded::Refused(Refusal::TooLarge, shown(&start)),
        PrivateRead::NotOurs => Loaded::Refused(Refusal::NotOurs, String::new()),
        PrivateRead::Failed => Loaded::Refused(Refusal::Unreadable, String::new()),
        PrivateRead::Bytes(bytes) => match String::from_utf8(bytes) {
            Err(e) => Loaded::Refused(Refusal::NotUtf8, shown(e.as_bytes())),
            Ok(text) => {
                let cleaned = clean(&text);
                // Edited outside the pad: shown cleaned, never silently rewritten.
                if cleaned == text { Loaded::Text(text) } else { Loaded::Refused(Refusal::NotClean, capped(&cleaned)) }
            }
        },
    }
}

/// What a refused file shows: its first `CAP` bytes as lossy UTF-8 (a scalar cut by the cap dropped
/// whole, not shown as U+FFFD), cleaned, capped again (a tab grows to four spaces).
fn shown(bytes: &[u8]) -> String {
    let bytes = bytes.get(..CAP).unwrap_or(bytes);
    let bytes = match std::str::from_utf8(bytes) {
        Err(e) if e.error_len().is_none() => bytes.get(..e.valid_up_to()).unwrap_or(bytes),
        _ => bytes,
    };
    capped(&clean(&String::from_utf8_lossy(bytes)))
}

/// `s`'s longest prefix of at most `CAP` bytes on a scalar boundary.
fn capped(s: &str) -> String {
    let mut end = s.len().min(CAP);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    s.get(..end).unwrap_or("").to_string()
}

/// Saves `text` to the tab file `file`; an empty pad removes the file.
pub fn save(state_dir: &Path, file: &str, text: &str) -> io::Result<()> {
    if text.is_empty() { remove_private(state_dir, file) } else { write_private(state_dir, file, text.as_bytes()) }
}

/// The numbers of the tabs to open: tab 1 always (absent is an empty tab), then each tab 2 to 9
/// whose entry exists, a link or a directory too (it opens read only).
pub fn list(state_dir: &Path) -> Vec<u8> {
    let present = |n: u8| file_of(n).is_some_and(|f| std::fs::symlink_metadata(state_dir.join(f)).is_ok());
    let mut numbers = vec![1];
    numbers.extend((2..=MAX_TABS as u8).filter(|n| present(*n)));
    numbers
}

/// The start of the tab file `file`, to name its tab: the first `START_BYTES` as lossy UTF-8, cleaned
/// (a scalar cut by the cap dropped whole); empty when absent; none when the file is not ours or
/// unreadable.
pub fn first_bytes(state_dir: &Path, file: &str) -> Option<String> {
    match read_private(state_dir, file, START_BYTES) {
        PrivateRead::Absent => Some(String::new()),
        PrivateRead::Bytes(bytes) | PrivateRead::TooLarge(bytes) => {
            let bytes = match std::str::from_utf8(&bytes) {
                Err(e) if e.error_len().is_none() => bytes.get(..e.valid_up_to()).unwrap_or(&bytes),
                _ => &bytes,
            };
            Some(clean(&String::from_utf8_lossy(bytes)))
        }
        PrivateRead::NotOurs | PrivateRead::Failed => None,
    }
}

/// The closed tab's file moved to the slot, replacing a slot of ours; a slot that is not ours is not
/// replaced and nothing moves.
pub fn set_aside(state_dir: &Path, file: &str) -> io::Result<()> {
    rename_over_private(state_dir, file, CLOSED)
}

/// The text of a tab whose file vanished behind the pad, written to the closed slot with the private
/// writer; a slot that is not a regular file of ours is refused (`PermissionDenied`), as for a rename.
pub fn keep_text(state_dir: &Path, text: &str) -> io::Result<()> {
    match read_private(state_dir, CLOSED, 1) {
        PrivateRead::Absent | PrivateRead::Bytes(_) | PrivateRead::TooLarge(_) => write_private(state_dir, CLOSED, text.as_bytes()),
        PrivateRead::NotOurs | PrivateRead::Failed => Err(io::Error::from(io::ErrorKind::PermissionDenied)),
    }
}

/// What a close does with the file of a tab whose text is empty: a 0-byte file is removed (the way an
/// empty pad's save removes it, so it never replaces the closed slot); a file with something in it
/// (changed on disk behind the pad) is set aside; no file is nothing to keep.
pub fn close_empty(state_dir: &Path, file: &str) -> io::Result<()> {
    let zero = std::fs::symlink_metadata(state_dir.join(file)).is_ok_and(|m| m.file_type().is_file() && m.len() == 0);
    if zero { save(state_dir, file, "") } else { set_aside(state_dir, file) }
}

/// The renames of a close's plan, `(from, to)` tab numbers, in order and never replacing. Returns the
/// steps done and the kind of the error that stopped the rest. A tab with no file has nothing to
/// move: its step counts as done.
pub fn renumber(state_dir: &Path, plan: &[(u8, u8)]) -> (usize, Option<io::ErrorKind>) {
    for (done, (from, to)) in plan.iter().enumerate() {
        let (Some(from), Some(to)) = (file_of(*from), file_of(*to)) else { return (done, Some(io::ErrorKind::InvalidInput)) };
        match rename_private(state_dir, from, to) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return (done, Some(e.kind())),
        }
    }
    (plan.len(), None)
}

/// The closed tab's slot moved to tab `number`'s file, which must not exist.
pub fn reopen(state_dir: &Path, number: u8) -> io::Result<()> {
    let file = file_of(number).ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
    rename_private(state_dir, CLOSED, file)
}

/// The file number of the tab last open, when the state file holds one digit from 1 to 9.
pub fn read_current(state_dir: &Path) -> Option<u8> {
    let PrivateRead::Bytes(bytes) = read_private(state_dir, CURRENT, 4) else { return None };
    let digit = bytes.trim_ascii();
    if digit.len() != 1 {
        return None;
    }
    digit.first().filter(|d| (b'1'..=b'9').contains(d)).map(|d| d - b'0')
}

/// Remembers `number` (1 to 9) as the tab last open.
pub fn write_current(state_dir: &Path, number: u8) -> io::Result<()> {
    if !(1..=9).contains(&number) {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    write_private(state_dir, CURRENT, &[b'0' + number, b'\n'])
}

/// Reads the pinned tab numbers (`1..=9`) from `PINS`; invalid or absent returns empty.
pub fn read_pins(state_dir: &Path) -> Vec<u8> {
    let PrivateRead::Bytes(bytes) = read_private(state_dir, PINS, 64) else { return Vec::new() };
    let mut pins: Vec<u8> = bytes.iter().filter(|b| (b'1'..=b'9').contains(b)).map(|b| b - b'0').collect();
    pins.sort_unstable();
    pins.dedup();
    pins
}

/// Persists `numbers` (`1..=9`) to `PINS`; removes the file when empty.
pub fn write_pins(state_dir: &Path, numbers: &[u8]) -> io::Result<()> {
    let mut valid: Vec<u8> = numbers.iter().copied().filter(|n| (1..=9).contains(n)).collect();
    valid.sort_unstable();
    valid.dedup();
    if valid.is_empty() {
        return remove_private(state_dir, PINS);
    }
    let mut bytes = Vec::with_capacity(valid.len() * 2);
    for (i, n) in valid.iter().enumerate() {
        if i > 0 {
            bytes.push(b' ');
        }
        bytes.push(b'0' + n);
    }
    bytes.push(b'\n');
    write_private(state_dir, PINS, &bytes)
}

/// Reads up to `CAP` bytes of `file` cleaned for on-demand global search and sidebar metadata;
/// `None` when the file is not ours or unreadable, empty when absent.
pub fn load_search_text(state_dir: &Path, file: &str) -> Option<String> {
    match read_private(state_dir, file, CAP as u64) {
        PrivateRead::Absent => Some(String::new()),
        PrivateRead::Bytes(bytes) | PrivateRead::TooLarge(bytes) => Some(shown(&bytes)),
        PrivateRead::NotOurs | PrivateRead::Failed => None,
    }
}

/// When the pad is due for a save: `SAVE_AFTER` after the first unsaved edit, only while open.
pub fn save_deadline(open: bool, dirty_since: Option<Instant>) -> Option<Instant> {
    if open { dirty_since.map(|t| t + SAVE_AFTER) } else { None }
}
