//! `ToolEnd`, what the external tool of an annotation or a text recognition came to.
//!
//! Never: log, or panic.
//! See: docs/features/captures.md

/// What the external tool of an annotation or a text recognition came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolEnd {
    /// The annotation tool exited 0 and wrote an image: it is copied.
    Annotated,
    /// The recognition tool exited 0 and printed this text (trimmed, not empty): it is copied.
    Text(String),
    /// Exited 0 with no output: the user closed it, silent.
    Cancelled,
    /// It could not start, exited with another code, was killed, or printed too much.
    Failed,
}
