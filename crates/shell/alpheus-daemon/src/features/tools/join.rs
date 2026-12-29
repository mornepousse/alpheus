//! The hook points of the Tools menu for the clipboard, the shield and the diagnostics tab.
//!
//! It is the only file of the menu that calls their own functions and types.
//!
//! Never:
//! - hold any state or start a thread, a process or a timer: each function asks the app or hands it a
//!   request;
//! - let another file of the menu call their own functions or types (a guardrail,
//!   `the_parallel_branches_are_named_only_in_tools_join`, looks for their names in this folder's
//!   other files).
//!
//! See: docs/features/tools-menu.md, and
//! docs/decisions.md ("The Tools menu reaches the clipboard, the shield and the diagnostics tab
//! through one file").

use crate::wayland::App;
use alpheus_launcher::tools::catalog::clip::Clip;
use smithay_client_toolkit::reexports::client::QueueHandle;
use std::time::Instant;

/// The control center tab of the diagnostics page, if this build has one: the slug `alpheus --tab`
/// accepts. `None` would hide the row.
pub const DIAGNOSTICS_TAB: Option<&str> = Some("diagnostics");

/// Whether the clipboard history can be opened: `[clipboard] enabled` and a data-control
/// protocol bound.
pub fn clipboard_available(app: &App) -> bool {
    app.clipboard_availability().is_ok()
}

/// The clipboard history as the Tools menu says it: available, off, or on without a protocol.
pub fn clipboard_state(app: &App) -> Clip {
    match app.clipboard_availability() {
        Ok(()) => Clip::Ready,
        Err(_) if app.bar.config.clipboard.enabled => Clip::NoProtocol,
        Err(_) => Clip::Off,
    }
}

/// Opens the clipboard history through the launcher's own opener (it replaces the Tools box).
pub fn open_clipboard(app: &mut App, qh: &QueueHandle<App>) {
    if clipboard_available(app) {
        app.launcher_open_clipboard(qh, Instant::now());
    }
}

/// Whether the shield's detail can be opened: `[shield]` is configured and the `quick` module is
/// on (the panel holds the detail).
pub fn shield_available(app: &App) -> bool {
    app.shield.is_some() && app.quick_enabled()
}
