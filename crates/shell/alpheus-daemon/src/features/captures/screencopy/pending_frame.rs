//! `PendingFrame`, a frame asked for and not yet answered.

use super::frame_data::FrameData;
use smithay_client_toolkit::reexports::client::Proxy;
use smithay_client_toolkit::reexports::protocols_wlr::screencopy::v1::client::zwlr_screencopy_frame_v1::ZwlrScreencopyFrameV1;

/// A frame asked for and not yet answered. Cancelling it (a capture that gave up waiting) destroys the
/// frame object and drops its answer and its buffer, so a late `ready` is never delivered; dropping
/// it without cancelling leaves the request to answer as usual.
pub struct PendingFrame(ZwlrScreencopyFrameV1);

impl PendingFrame {
    /// The frame just asked for.
    pub(super) fn new(frame: ZwlrScreencopyFrameV1) -> PendingFrame {
        PendingFrame(frame)
    }

    /// Gives the frame up: no answer will be delivered and the buffer goes with it.
    pub fn cancel(self) {
        if let Some(data) = self.0.data::<FrameData>() {
            data.cancel();
        }
        self.0.destroy();
    }
}
