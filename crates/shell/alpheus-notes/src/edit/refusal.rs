//! `Refusal`, why a notes file is shown read only and never written.
//!
//! Never: panic, or log.
//! See: docs/features/notes.md

/// Why a notes file is shown read only and never written: a file alpheus cannot take over safely is
/// never truncated by the pad's first save.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    TooLarge,
    NotUtf8,
    NotOurs,
    Unreadable,
    /// Text `clean` would change (CRLF, a tab, a control: edited outside the pad): shown cleaned,
    /// never silently rewritten.
    NotClean,
}

impl Refusal {
    pub fn word(self) -> &'static str {
        match self {
            Refusal::TooLarge => "is too large",
            Refusal::NotUtf8 => "is not UTF-8",
            Refusal::NotOurs => "is not ours",
            Refusal::Unreadable => "could not be read",
            Refusal::NotClean => "has tabs or control characters",
        }
    }

    /// The help row's message for a refused file.
    pub(super) fn message(self, file: &str) -> String {
        format!("read only: {file} {}", self.word())
    }
}
