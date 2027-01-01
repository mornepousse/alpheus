//! `TabMove`, what a tab key asks for.
//!
//! Never: panic, or log.
//! See: docs/features/notes.md

/// What a tab key asks for. `Jump` carries the 1-based position; `Select` carries a 0-based index
/// from the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabMove {
    New,
    Close,
    Next,
    Prev,
    Jump(u8),
    Select(usize),
    Pin,
    Reopen,
}
