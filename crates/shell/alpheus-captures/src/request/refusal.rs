//! `Refusal`, why a verb does nothing.
//!
//! Never: say a name, a path or a geometry.
//! See: docs/features/captures.md

/// Why a verb does nothing; the text is what `alpheus-launch` prints (exit 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The compositor has no screencopy protocol: the captures are off.
    NoScreencopy,
    /// The verb's external tool is `[]` in `[captures]`.
    NoTool,
    /// `stop` while nothing records.
    NotRecording,
}

impl Refusal {
    /// A fixed sentence: never a name, a path or a geometry.
    pub fn text(self) -> &'static str {
        match self {
            Refusal::NoScreencopy => "captures are off: the compositor offers no screencopy",
            Refusal::NoTool => "this capture has no tool configured in [captures]",
            Refusal::NotRecording => "no recording is running",
        }
    }
}
