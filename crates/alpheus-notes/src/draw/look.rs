//! `Look`, how a span of the tab row is drawn.
//!
//! Never: panic, or log.
//! See: docs/features/notes.md

/// How a span of the tab row is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Current,
    Other,
    Warn,
}
