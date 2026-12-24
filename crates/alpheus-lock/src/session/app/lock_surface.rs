//! `LockSurface`, one output's lock surface with its viewport, its content subsurface and its buffers.

use smithay_client_toolkit::reexports::client::protocol::{wl_output, wl_subsurface, wl_surface};
use smithay_client_toolkit::reexports::protocols::wp::viewporter::client::wp_viewport::WpViewport;
use smithay_client_toolkit::session_lock::SessionLockSurface;
use smithay_client_toolkit::shm::slot::{Buffer, SlotPool};

pub(super) struct Painted {
    pub(super) buffer: Buffer,
    /// Physical px.
    pub(super) size: (u32, u32),
}

pub(super) struct LockSurface {
    pub(super) output: wl_output::WlOutput,
    pub(super) name: String,
    pub(super) lock_surface: SessionLockSurface,
    /// Some when the background is stretched; destroyed before the surface (`Drop`).
    pub(super) viewport: Option<WpViewport>,
    /// The clock and field; Some only with a viewport and a subcompositor.
    pub(super) content: Option<Content>,
    /// The shared 1x1 buffer is attached (once per surface).
    pub(super) attached: bool,
    /// The whole-output fallback's buffers only.
    pub(super) pool: Option<SlotPool>,
    pub(super) buffers: Vec<Painted>,
    /// Logical size of the last configure; (0, 0) before the first: nothing is committed until then.
    pub(super) size: (u32, u32),
    pub(super) scale: i32,
}

/// The subsurface carrying the clock, date and field: the content box's buffers only.
pub(super) struct Content {
    pub(super) surface: wl_surface::WlSurface,
    pub(super) sub: wl_subsurface::WlSubsurface,
    pub(super) pool: Option<SlotPool>,
    pub(super) buffers: Vec<Painted>,
    /// A repaint found both buffers held by the compositor: retried after the next dispatch.
    pub(super) stale: bool,
}

impl Drop for LockSurface {
    fn drop(&mut self) {
        // The subsurface, then its surface, before the lock surface goes.
        if let Some(content) = self.content.take() {
            content.sub.destroy();
            content.surface.destroy();
        }
        if let Some(viewport) = self.viewport.take() {
            viewport.destroy();
        }
    }
}
