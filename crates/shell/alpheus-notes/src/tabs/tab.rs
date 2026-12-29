//! `Tab`, one tab of the row.
//!
//! Never: panic, log, or touch the disk.
//! See: docs/features/notes.md

use crate::tabs::name::NEW_NAME;

/// One tab of the row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tab {
    /// Its file's number, 1 to 9: not its position, holes are allowed.
    pub number: u8,
    pub name: String,
    /// Its file is not ours: shown, never closed.
    pub read_only: bool,
}

impl Tab {
    pub(super) fn fresh(number: u8) -> Tab {
        Tab { number, name: NEW_NAME.to_string(), read_only: false }
    }
}
