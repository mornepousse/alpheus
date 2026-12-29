//! `CaptureDone`, what a capture's answer is handed to.

use super::capture_error::CaptureError;
use alpheus_captures::pixels::frame::Frame;

/// What a capture's answer is handed to: called exactly once, on the daemon's thread, from the
/// Wayland dispatch. The glue sends the result to its mail.
pub type CaptureDone = Box<dyn FnOnce(Result<Frame, CaptureError>) + Send>;
