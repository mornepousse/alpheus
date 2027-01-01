//! Appending text to the active notepad tab without opening the pad (`--notes-append`).
//!
//! Never: log the note, panic, overwrite a refused file, or exceed `CAP`.
//! See: docs/features/notes.md

use crate::disk::store::{self, Loaded};
use crate::tabs::files::{FIRST, file_of};
use crate::text::clean::clean;
use crate::text::pad::CAP;
use std::io;
use std::path::Path;

/// Why appending to a note was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppendError {
    /// Cleaned input had no characters left to append.
    Empty,
    /// Appending would exceed the pad's 64 KiB cap.
    Full,
    /// The target tab is read only (holds the user-facing refusal message).
    ReadOnly(String),
    /// The private writer could not save the file.
    Io(io::ErrorKind),
}

impl AppendError {
    pub fn message(&self) -> String {
        match self {
            AppendError::Empty => "nothing to append".to_string(),
            AppendError::Full => "the pad is full (64 KiB)".to_string(),
            AppendError::ReadOnly(msg) => msg.clone(),
            // The glue adds the error's word (`features/notes/app.rs`): this pure part names no log.
            AppendError::Io(_) => "notes not saved".to_string(),
        }
    }
}

/// Combines `existing` with cleaned `raw`, inserting a newline separator when `existing` is
/// non-empty and does not already end with one. Trailing newlines on `raw` are trimmed so piped
/// lines do not pile up blank lines.
pub fn append_text(existing: &str, raw: &str) -> Result<String, AppendError> {
    let cleaned = clean(raw);
    let entry = cleaned.trim_end_matches('\n');
    if entry.is_empty() {
        return Err(AppendError::Empty);
    }
    let combined = if existing.is_empty() {
        entry.to_string()
    } else if existing.ends_with('\n') {
        format!("{existing}{entry}")
    } else {
        format!("{existing}\n{entry}")
    };
    if combined.len() > CAP {
        return Err(AppendError::Full);
    }
    Ok(combined)
}

/// The active tab's file name on disk: the remembered tab when it still exists, else tab 1.
pub fn active_file(state_dir: &Path) -> &'static str {
    let numbers = store::list(state_dir);
    let number = store::read_current(state_dir).filter(|n| numbers.contains(n)).unwrap_or(1);
    file_of(number).unwrap_or(FIRST)
}

/// Loads the active tab from `state_dir`, appends cleaned `raw`, and writes it back atomically.
/// Never overwrites a file that `store::load` refuses (too large, not ours, invalid UTF-8, or
/// containing uncleaned controls).
pub fn append_to_active(state_dir: &Path, raw: &str) -> Result<(), AppendError> {
    let file = active_file(state_dir);
    let existing = match store::load(state_dir, file) {
        Loaded::Text(t) => t,
        Loaded::Refused(r, _) => return Err(AppendError::ReadOnly(r.message(file))),
    };
    let combined = append_text(&existing, raw)?;
    store::save(state_dir, file, &combined).map_err(|e| AppendError::Io(e.kind()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use alpheus_common::temp_path::TempPath;

    #[test]
    fn append_text_joins_cleanly_and_enforces_cap() {
        assert_eq!(append_text("", "buy milk\n"), Ok("buy milk".into()));
        assert_eq!(append_text("first", "second\r\n"), Ok("first\nsecond".into()));
        assert_eq!(append_text("first\n", "second"), Ok("first\nsecond".into()));
        assert_eq!(append_text("a", "\tindented\r\nline 2\n"), Ok("a\n    indented\nline 2".into()));
        assert_eq!(append_text("a", "\n\r\u{0007}"), Err(AppendError::Empty));
        assert_eq!(append_text(&"a".repeat(CAP), "b"), Err(AppendError::Full));
        assert_eq!(append_text(&"a".repeat(CAP - 2), "x"), Ok(format!("{}\nx", "a".repeat(CAP - 2))));
        assert_eq!(append_text(&"a".repeat(CAP - 1), "x"), Err(AppendError::Full));
    }

    #[test]
    fn append_to_active_targets_current_tab_and_refuses_read_only_files() {
        let t = TempPath::dir("notes-append");
        // The state folder `save` creates (0700), as the store's own tests do: the temporary
        // folder itself is not private and its files are refused as not ours.
        let dir = t.join("alpheus");
        let second = file_of(2).expect("tab 2");
        // Absent file: creates tab 1.
        append_to_active(&dir, "first line\n").expect("first append");
        assert_eq!(store::load(&dir, FIRST), Loaded::Text("first line".into()));

        // Second append adds a newline separator.
        append_to_active(&dir, "second line").expect("second append");
        assert_eq!(store::load(&dir, FIRST), Loaded::Text("first line\nsecond line".into()));

        // Switches to tab 2 when current points there and tab 2 exists.
        store::save(&dir, second, "tab two").expect("seed tab 2");
        store::write_current(&dir, 2).expect("set current");
        append_to_active(&dir, "more").expect("append tab 2");
        assert_eq!(store::load(&dir, second), Loaded::Text("tab two\nmore".into()));
        assert_eq!(store::load(&dir, FIRST), Loaded::Text("first line\nsecond line".into()));

        // Refuses an externally corrupted (non-UTF-8) file without overwriting it.
        std::fs::write(dir.join(second), [0xff, 0xfe]).expect("corrupt tab 2");
        let err = append_to_active(&dir, "should fail").unwrap_err();
        assert!(matches!(err, AppendError::ReadOnly(_)), "{err:?}");
        assert_eq!(std::fs::read(dir.join(second)).unwrap(), [0xff, 0xfe]);
    }
}
