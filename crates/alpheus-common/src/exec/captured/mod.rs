//! `Captured`, a command's standard output read by `capture`; how it ended and its limits beside it.

pub mod end;
pub mod limits;

use end::CaptureEnd;

/// A command's standard output read by `capture`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Captured {
    /// As read, cut at the caps: a capped or timed out read may end in the middle of a line.
    pub stdout: Vec<u8>,
    pub end: CaptureEnd,
}
