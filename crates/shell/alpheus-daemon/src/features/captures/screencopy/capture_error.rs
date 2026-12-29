//! `CaptureError`, why a capture gave no frame.

/// Why a capture gave no frame. Never carries text: the glue logs a fixed word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureError {
    /// The compositor said `failed` (the output went away, a mode change, a refusal).
    Failed,
    /// No pixel format it offered is one we read, or the size it announced is absurd.
    Unsupported,
    /// The shared buffer could not be made.
    Buffer,
}
