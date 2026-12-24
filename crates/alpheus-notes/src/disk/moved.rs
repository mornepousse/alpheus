//! `Moved`, whether a tab move changed the tab showing.
//!
//! Never: panic, or log.
//! See: docs/features/notes.md

/// Whether a tab move changed the tab showing (the caller then resets what belongs to the old one).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moved {
    Stayed,
    Entered,
}
