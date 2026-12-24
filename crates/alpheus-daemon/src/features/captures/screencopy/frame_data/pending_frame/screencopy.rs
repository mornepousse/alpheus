//! `Screencopy`, the bound screencopy manager: it asks for one frame of an output.

use super::super::{FrameData, Grab};
use super::PendingFrame;
use crate::features::captures::screencopy::capture_done::CaptureDone;
use crate::wayland::App;
use smithay_client_toolkit::reexports::client::globals::GlobalList;
use smithay_client_toolkit::reexports::client::protocol::wl_output::WlOutput;
use smithay_client_toolkit::reexports::client::{Dispatch, QueueHandle, delegate_noop};
use smithay_client_toolkit::reexports::protocols_wlr::screencopy::v1::client::zwlr_screencopy_frame_v1::ZwlrScreencopyFrameV1;
use smithay_client_toolkit::reexports::protocols_wlr::screencopy::v1::client::zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1;
use smithay_client_toolkit::shm::Shm;
use std::sync::Mutex;

/// The bound screencopy manager. Binding it costs nothing at rest; absent, the captures are off.
pub struct Screencopy {
    manager: ZwlrScreencopyManagerV1,
}

impl Screencopy {
    /// Binds the manager (versions 1 to 3); `None` when the compositor has none.
    pub fn bind<D>(globals: &GlobalList, qh: &QueueHandle<D>) -> Option<Screencopy>
    where
        D: Dispatch<ZwlrScreencopyManagerV1, ()> + 'static,
    {
        let manager = globals.bind::<ZwlrScreencopyManagerV1, _, _>(qh, 1..=3, ()).ok()?;
        Some(Screencopy { manager })
    }

    /// Asks for one frame of `output`, cursor not drawn. `done` is called once with the frame or
    /// the error, unless the returned `PendingFrame` is cancelled first; `shm` only lends its
    /// `wl_shm` to the frame's own pool.
    pub fn request<D>(&self, output: &WlOutput, shm: &Shm, qh: &QueueHandle<D>, done: CaptureDone) -> PendingFrame
    where
        D: Dispatch<ZwlrScreencopyFrameV1, FrameData> + 'static,
    {
        let grab = Grab { shm: Shm::from(shm.wl_shm().clone()), done: Some(done), shape: None, held: None, y_invert: false };
        PendingFrame(self.manager.capture_output(0, output, qh, FrameData(Mutex::new(grab))))
    }
}

impl App {
    /// Asks for one frame of `output`; None (and `done` never called) when the compositor has no
    /// screencopy. The one capture at a time rule is the caller's.
    pub fn capture_output(&self, output: &WlOutput, qh: &QueueHandle<App>, done: CaptureDone) -> Option<PendingFrame> {
        self.screencopy.as_ref().map(|s| s.request(output, &self.shm, qh, done))
    }
}

// The manager has no events.
delegate_noop!(App: ignore ZwlrScreencopyManagerV1);
