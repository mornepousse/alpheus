//! `Fit`, whether an insertion went into the pad whole.
//!
//! Never: panic, or log.
//! See: docs/features/notes.md

/// Whether an insertion went in whole or was cut to the cap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    Whole,
    Cut,
}
