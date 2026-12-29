//! `Scope`, what is captured.
//!
//! Never: log, or panic.
//! See: docs/features/captures.md

/// What is captured.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    #[default]
    /// The whole focused output.
    Screen,
    /// An area picked with the selector.
    Area,
    /// One pixel's colour, picked on the frozen output.
    Pick,
}
