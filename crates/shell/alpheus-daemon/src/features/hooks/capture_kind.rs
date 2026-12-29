//! `CaptureKind`, the three things the privacy indicators watch.

/// The three things the privacy indicators watch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureKind {
    Microphone,
    Camera,
    Screen,
}
