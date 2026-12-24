//! What a socket request does to the launcher, decided purely from what is open.

use crate::features::launcher::host::action::Action;
use crate::features::launcher::host::opened::Opened;
use crate::shell::debounce::toggle_is_debounced;
use crate::shell::overlay::CloseReason;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_launcher::state::launcher::Launcher;
use std::time::Duration;

/// The open model's kind.
pub(super) fn opened(model: &Launcher) -> Opened {
    if model.is_script() {
        Opened::Script
    } else if model.is_switcher() {
        Opened::Switcher
    } else if model.mode == alpheus_launcher::matching::mode::Mode::Clipboard {
        Opened::Clipboard
    } else if model.mode == alpheus_launcher::matching::mode::Mode::Processes {
        Opened::Processes
    } else if model.at_binds() {
        Opened::Binds
    } else if model.mode == alpheus_launcher::matching::mode::Mode::Tools {
        // A Mod+Space open that jumped in with `/` counts: `--tools` closes it.
        Opened::Tools
    } else {
        Opened::Apps
    }
}

/// open: None (closed), else what is open (`Opened`). `since_open` is the time elapsed
/// since the launcher opened (ignored when `open` is None). The Reply, when Some, is sent at once
/// on this connection: Toggle/Close/Calc → Done (Toggle and Calc close an open script launcher: its own client gets
/// Cancelled through launcher_close, unless debounced — see `TOGGLE_DEBOUNCE`); Dmenu while a script
/// is open → (Nothing, Some(Busy)); Dmenu otherwise → (OpenScript, None).
// one row per (request, state): the toggles repeat their bodies on purpose, each row kept beside its comment.
#[expect(clippy::match_same_arms, reason = "each arm names its own case, kept apart to be read")]
pub(super) fn decide(request: Request, open: Option<Opened>, since_open: Duration) -> (Action, Option<Reply>) {
    match (request, open) {
        (Request::Toggle, None) => (Action::OpenApps, Some(Reply::Done)),
        // A second `--calc` closes the calculator, as a Toggle does, with the same debounce
        // against a re-fired press bind.
        (Request::Calc, None) => (Action::OpenCalc, Some(Reply::Done)),
        (Request::Calc, Some(_)) if toggle_is_debounced(since_open) => (Action::Nothing, Some(Reply::Done)),
        (Request::Calc, Some(_)) => (Action::Close(CloseReason::Toggle), Some(Reply::Done)),
        // A repeated `--windows` (Alt+Tab held) steps to the next window, except within the debounce of the
        // switcher's own open (a press-bind refire would move the selection off the previous window).
        (Request::Windows, Some(Opened::Switcher)) if toggle_is_debounced(since_open) => (Action::Nothing, Some(Reply::Done)),
        (Request::Windows, Some(Opened::Switcher)) => (Action::StepWindows, Some(Reply::Done)),
        // From nothing, an app launcher or a script menu: the switcher replaces it, as a script does.
        (Request::Windows, _) => (Action::OpenWindows, Some(Reply::Done)),
        // `--clipboard` toggles the history (with the same debounce against a re-fired press bind)
        // and replaces anything else open, as `--windows` does.
        (Request::Clipboard, None) => (Action::OpenClipboard, Some(Reply::Done)),
        (Request::Clipboard, Some(Opened::Clipboard)) if toggle_is_debounced(since_open) => (Action::Nothing, Some(Reply::Done)),
        (Request::Clipboard, Some(Opened::Clipboard)) => (Action::Close(CloseReason::Toggle), Some(Reply::Done)),
        (Request::Clipboard, Some(_)) => (Action::OpenClipboard, Some(Reply::Done)),
        // `--tools` toggles the menu (with the debounce against a re-fired press
        // bind) and replaces anything else open, as `--clipboard` does.
        (Request::Tools, None) => (Action::OpenTools, Some(Reply::Done)),
        (Request::Tools, Some(Opened::Tools | Opened::Binds)) if toggle_is_debounced(since_open) => (Action::Nothing, Some(Reply::Done)),
        (Request::Tools, Some(Opened::Tools | Opened::Binds)) => (Action::Close(CloseReason::Toggle), Some(Reply::Done)),
        (Request::Tools, Some(_)) => (Action::OpenTools, Some(Reply::Done)),
        // `--binds` toggles the Keybindings level alone the same way, and replaces anything else
        // open, the Tools menu at another level included.
        (Request::Binds, None) => (Action::OpenBinds, Some(Reply::Done)),
        (Request::Binds, Some(Opened::Binds)) if toggle_is_debounced(since_open) => (Action::Nothing, Some(Reply::Done)),
        (Request::Binds, Some(Opened::Binds)) => (Action::Close(CloseReason::Toggle), Some(Reply::Done)),
        (Request::Binds, Some(_)) => (Action::OpenBinds, Some(Reply::Done)),
        // `--kill` toggles the list (with the same debounce) and replaces anything else open.
        (Request::Kill, None) => (Action::OpenProcesses, Some(Reply::Done)),
        (Request::Kill, Some(Opened::Processes)) if toggle_is_debounced(since_open) => (Action::Nothing, Some(Reply::Done)),
        (Request::Kill, Some(Opened::Processes)) => (Action::Close(CloseReason::Toggle), Some(Reply::Done)),
        (Request::Kill, Some(_)) => (Action::OpenProcesses, Some(Reply::Done)),
        // The socket still answers Done (alpheus-launch must exit 0), but no Close
        // action: the Hyprland press-bind refire must not take the box right back down.
        (Request::Toggle, Some(_)) if toggle_is_debounced(since_open) => (Action::Nothing, Some(Reply::Done)),
        (Request::Toggle, Some(_)) => (Action::Close(CloseReason::Toggle), Some(Reply::Done)),
        (Request::Close, None) => (Action::Nothing, Some(Reply::Done)),
        (Request::Close, Some(_)) => (Action::Close(CloseReason::Close), Some(Reply::Done)),
        (Request::Dmenu { .. }, Some(Opened::Script)) => (Action::Nothing, Some(Reply::Busy)),
        (Request::Dmenu { prompt, lines, flags }, _) => (Action::OpenScript { prompt, lines, flags }, None),
        // Not the launcher's: `watch_connection` answers them (`route`, exhaustive, names who)
        // before they could reach here. Answered all the same, never a panic.
        _ => (Action::Nothing, Some(Reply::Error("not a launcher request".into()))),
    }
}

/// The launcher's state after `action`.
#[cfg(test)]
pub(super) fn open_after(open: Option<Opened>, action: &Action) -> Option<Opened> {
    match action {
        Action::Nothing | Action::StepWindows => open,
        // The calculator is not a script: it stands for the apps' state (Dmenu replaces it).
        Action::OpenApps | Action::OpenCalc => Some(Opened::Apps),
        Action::Close(_) => None,
        Action::OpenScript { .. } => Some(Opened::Script),
        Action::OpenWindows => Some(Opened::Switcher),
        Action::OpenClipboard => Some(Opened::Clipboard),
        Action::OpenTools => Some(Opened::Tools),
        Action::OpenBinds => Some(Opened::Binds),
        Action::OpenProcesses => Some(Opened::Processes),
    }
}
