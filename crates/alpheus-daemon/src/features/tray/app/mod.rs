//! The tray's state on the daemon: the frame request that serves its dirty properties.
//!
//! Never:
//! - ask a second frame callback while one is pending (`frame_asked`);
//! - start a thread or a command (a guardrail, `the_tray_spawns_no_thread`, covers this file).
//!
//! See: docs/features/tray.md, docs/decisions.md ("A burst of tray changes is redrawn once per frame
//! callback")

use smithay_client_toolkit::reexports::client::protocol::wl_surface::WlSurface;

/// The tray's bookkeeping on the daemon: the frame request that serves its dirty properties. Its
/// connection is the session bus's (`startup/bus.rs`).
pub(crate) struct TrayApp {
    /// The bar surface whose frame callback was asked for the tray's dirty properties (None: none asked).
    frame_pending: Option<WlSurface>,
}

impl TrayApp {
    pub(crate) fn new() -> TrayApp {
        TrayApp { frame_pending: None }
    }

    /// A frame callback is asked and not yet answered.
    pub(crate) fn frame_asked(&self) -> bool {
        self.frame_pending.is_some()
    }

    pub(crate) fn ask_frame(&mut self, surface: WlSurface) {
        self.frame_pending = Some(surface);
    }

    /// The ask on `surface` is over, its frame came or its bar went: true when it was the one asked,
    /// and the ask is cleared.
    pub(crate) fn clear_frame_of(&mut self, surface: &WlSurface) -> bool {
        let ours = self.frame_pending.as_ref() == Some(surface);
        if ours {
            self.frame_pending = None;
        }
        ours
    }
}

#[cfg(test)]
mod tests;
