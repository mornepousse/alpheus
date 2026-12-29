//! What reaches the loop from a capture.

use crate::features::captures::screencopy::capture_error::CaptureError;
use alpheus_captures::pixels::frame::Frame;
use alpheus_captures::steps::cause::Cause;
use alpheus_captures::steps::finish::Finish;

/// What reaches the loop from a capture: the compositor's frame, then the worker's ending.
pub enum CaptureMail {
    /// The frame of the capture numbered by the first field (`Flow::generation`).
    Frame(u64, Result<Frame, CaptureError>),
    /// Why the worker's copy or save failed, sent just before that ending.
    Why(u64, Cause),
    /// The worker's ending of the capture numbered by the first field.
    Delivered(u64, Finish),
}
