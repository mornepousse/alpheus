//! The application launcher: layer-shell surfaces built at open and freed at close.
//!
//! This folder is the glue: the host, the Wayland side, Open folder's call. The pure
//! half (matching, model, run, view, the Tools menu) is `alpheus-launcher`; the sources it lists
//! (desktop entries, history, symbols, recent files, ...) are `alpheus-launcher-kit`.
//!
//! See: docs/features/launcher.md and docs/decisions.md ("Nothing of the launcher stays resident while it
//! is closed", "A launched program is never a child of the bar").

mod host;
pub mod show;
mod surface;

pub(crate) use host::{launcher_windows_changed, open::load_history, scan_mail::launcher_scan_mail};
pub use show::ShowRun;
pub use surface::OpenLauncher;
pub(crate) use surface::draw::launcher_configured;
pub(crate) use surface::out::Out;

/// The switches' draws, coalesced: a state's answer marks the box and asks one frame callback, and
/// the box is drawn then, once for every answer adopted meanwhile.
#[derive(Debug, Default)]
pub(crate) struct FrameBatch {
    asked: bool,
    dirty: bool,
}

impl FrameBatch {
    /// A change to show. True: no frame is pending, one is to be asked.
    pub(crate) fn changed(&mut self) -> bool {
        self.dirty = true;
        !std::mem::replace(&mut self.asked, true)
    }

    /// The asked frame came. True: a change still waits to be drawn.
    pub(crate) fn frame(&mut self) -> bool {
        self.asked = false;
        std::mem::take(&mut self.dirty)
    }

    /// The box was rendered, whatever asked for it: every change so far is in it.
    pub(crate) fn drawn(&mut self) {
        self.dirty = false;
    }
}

#[cfg(test)]
mod tests;
