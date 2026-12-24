//! What a request asks of the launcher.

use crate::shell::overlay::CloseReason;
use alpheus_common::launcher_ipc::dmenu_flags::DmenuFlags;

/// What the daemon does with a request, decided purely (tested without Wayland).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Nothing,
    OpenApps,
    /// `--calc`: the calculator, with no scan.
    OpenCalc,
    /// `--windows`: the window switcher, with no scan.
    OpenWindows,
    /// `--clipboard`: the history alone, replacing any other open launcher.
    OpenClipboard,
    /// `--tools`: the Tools menu alone, replacing any other open launcher.
    OpenTools,
    /// `--binds`: the Tools menu's Keybindings level alone, replacing any other open launcher.
    OpenBinds,
    /// `--kill`: the kill list alone, replacing any other open launcher.
    OpenProcesses,
    /// `--windows` while the switcher is open: select the next window.
    StepWindows,
    Close(CloseReason),
    /// Replaces an open app launcher (closed with CloseReason::Replaced) or opens fresh;
    /// the connection is kept (`Conn::into_pending`) for the answer.
    OpenScript {
        prompt: Option<String>,
        lines: Vec<String>,
        flags: DmenuFlags,
    },
}
