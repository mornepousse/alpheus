//! `Finish`, how a capture ended.
//!
//! Never: hold a path (a file is known by its name).
//! See: docs/features/captures.md

use crate::request::scope::Scope;
use crate::steps::cause::Cause;

/// How a capture ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finish {
    /// The selector was cancelled: silent.
    Cancelled,
    Copied(Scope),
    /// The colour picker's value copied; its text (the notice gives it, the log never does).
    Picked(String),
    /// Saved; the file's name, never its path.
    Saved(String),
    /// The compositor gave no frame, or the area held no pixel.
    CaptureFailed,
    /// The frame was fine but the copy command did not take it; why, when that can be said.
    CopyFailed(Option<Cause>),
    SaveFailed(Option<Cause>),
    /// Not an ending: the image is written for the external tool, which runs next.
    Prepared,
    /// The annotation tool's image copied.
    Annotated,
    /// The recognised text copied (the notice never gives it, the log neither).
    TextCopied,
    /// The external tool could not start, failed, was killed or printed too much.
    ToolFailed,
    /// A recording ended and its file is there; the file's name, never its path.
    Recorded(String),
    /// The recorder could not start, failed, was killed, or left no file.
    RecordFailed,
}

impl Finish {
    /// Whether the clipboard now holds this capture: only a copy that succeeded.
    pub fn touches_the_clipboard(&self) -> bool {
        matches!(self, Finish::Copied(_) | Finish::Picked(_) | Finish::Annotated | Finish::TextCopied)
    }
}
