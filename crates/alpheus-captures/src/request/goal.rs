//! `Goal`, what becomes of the capture.
//!
//! Never: log, or panic.
//! See: docs/features/captures.md

/// What becomes of the capture.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Goal {
    /// On the clipboard, through `launcher.toml`'s `copy`: the image, or the colour picker's value.
    #[default]
    Copy,
    /// In the pictures folder.
    Save,
    /// Handed to `[captures] annotate`; the image it writes back is copied.
    Annotate,
    /// Handed to `[captures] ocr`; the text it prints is copied.
    Ocr,
    /// Recorded by `[captures] record`, which alpheus starts and stops.
    Record,
}
