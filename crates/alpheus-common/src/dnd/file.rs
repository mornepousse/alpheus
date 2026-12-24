//! The do-not-disturb state file's text: empty, `until <unix>` or `sharing`.
//!
//! The daemon writes this file (`state_file`) and reads it back at start. The control center's tile
//! only checks that it exists: any file that exists means on.
//!
//! Never:
//! - read a file or the clock: the caller passes the text;
//! - panic (a guardrail covers this file).
//!
//! See: docs/decisions.md ("The do-not-disturb file holds one of three forms").

/// Do-not-disturb's file under the state directory: any file means on to
/// other readers (a session script reading the state); its text says whether it ends
/// (`until <unix>`) or came from a screen share (`sharing`). See docs/decisions.md, "The
/// do-not-disturb file holds one of three forms".
pub const DND_FILE: &str = "dnd";

/// What the state file holds: empty, `until <unix>` or `sharing`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Saved {
    On,
    Until(u64),
    Sharing,
}

/// The text written to the state file for `s`; `parse_saved` reads it back.
pub fn saved_text(s: Saved) -> String {
    match s {
        Saved::On => String::new(),
        Saved::Until(t) => format!("until {t}\n"),
        Saved::Sharing => "sharing\n".into(),
    }
}

/// Reads a file's text back; anything unreadable as the other two forms (empty included) is `On`:
/// a file that exists was always "on".
pub fn parse_saved(text: &str) -> Saved {
    let text = text.trim();
    if text == "sharing" {
        return Saved::Sharing;
    }
    let Some(rest) = text.strip_prefix("until ") else { return Saved::On };
    let digits = rest.trim();
    // Digits only: `parse` alone would also accept a leading `+`. (An empty `digits` cannot reach
    // here: `text` is trimmed, so something follows "until "; and an empty string fails `parse`.)
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Saved::On;
    }
    // A number too large for u64 is unreadable too, so on.
    match digits.parse::<u64>() {
        Ok(end) => Saved::Until(end),
        Err(_) => Saved::On,
    }
}
