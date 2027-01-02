//! The refusals of a daemon older than this program: told apart from its other errors, and said naming the option.

use alpheus_ipc::backends::daemon::is_older_refusal;
use alpheus_ipc::launcher_ipc::dmenu_flags::DmenuFlags;
use alpheus_ipc::launcher_ipc::request::Request;
use alpheus_ipc::launcher_ipc::verbs::dnd_end::DndEnd;

/// A daemon older than `--index`/`--password`/`--visible` (an upgrade not followed by a restart) decodes
/// only `dmenu <prompt> <len>`: the trailing flag words make the whole header an unknown request,
/// which `socket::describe` reports as this exact text — stable since the socket's first version.
/// Only that refusal of a flagged request reads as "this daemon cannot serve it": exit 3, so the
/// caller falls back to fuzzel with the flags intact. Never a retry without them: an index would
/// come back as a line's text, a password typed in clear. Any other error (busy, too large, a
/// current daemon refusing a word) stays a plain error, 2.
const OLD_DAEMON_REFUSAL: &str = "malformed request: unknown request \"dmenu\"";

/// What a daemon that knows `--index`/`--password` but not `--visible` answers it.
const NO_VISIBLE_REFUSAL: &str = "malformed request: unknown dmenu flag \"visible\"";

/// What a daemon that knows the flags above but not `--columns` answers it.
const NO_COLUMNS_REFUSAL: &str = "malformed request: unknown dmenu flag \"columns\"";

/// The message for a request that a daemon answering `error` is too old to serve, if `error` is
/// such a refusal (exit 3, so a caller may fall back). A dmenu is refused only for the flags it
/// carries; every other request, for itself.
pub(super) fn too_old_for(request: &Request, error: &str) -> Option<String> {
    match request {
        Request::Dmenu { flags, .. } if refuses_flags(error, flags) => Some(too_old_message(newest_flag(flags))),
        Request::Dmenu { .. } => None,
        _ => too_old(option_of(request), error),
    }
}

/// The message when `error` is the daemon's answer to a request or a word it does not know: the
/// running daemon is older than this program, whatever the option.
fn too_old(option: &str, error: &str) -> Option<String> {
    is_older_refusal(error).then(|| too_old_message(option))
}

/// The fixed sentence for an option the running daemon does not know.
fn too_old_message(option: &str) -> String {
    format!("the running daemon is older than this alpheus-launch and does not know `{option}`; restart it")
}

/// The option that makes `request`, for the message.
fn option_of(request: &Request) -> &'static str {
    match request {
        Request::Toggle => "--toggle",
        Request::Close => "--close",
        Request::Dmenu { .. } => "--dmenu",
        Request::Calc => "--calc",
        Request::Windows => "--windows",
        Request::Notes => "--notes",
        Request::NotesAppend(_) => "--notes-append",
        Request::Clipboard => "--clipboard",
        Request::ClipboardClear => "--clipboard-clear",
        Request::Tools => "--tools",
        Request::Binds => "--binds",
        Request::Kill => "--kill",
        Request::Power => "--power",
        Request::Dnd(_) => "--dnd",
        Request::DndOn(DndEnd::For(_)) => "--dnd on --for",
        Request::DndOn(DndEnd::Until(_)) => "--dnd on --until",
        Request::ClearNotifications => "--clear-notifications",
        Request::FailedRefresh => "--failed-refresh",
        Request::Osd(_) => "--osd",
        Request::OsdShow(_) => "--osd show",
        Request::Custom(_) => "--custom",
        Request::Bar(_) => "--bar",
        Request::Quick(_) => "--quick",
        Request::Popup(_) => "--popup",
        Request::Timer(_) => "--timer",
        Request::Outputs | Request::OutputsTry(_) | Request::OutputsKeep | Request::OutputsRevert => "displays",
        Request::Shield(_) => "--shield",
        Request::Capture(_) => "--capture",
        Request::Wallpaper(_) => "--wallpaper",
        Request::Center(_) => "--center",
        // The control center's own verbs: this client never sends them.
        Request::Battery
        | Request::BatteryAsk(_)
        | Request::NightLight
        | Request::NightLightSet(_)
        | Request::ShieldDevices
        | Request::ShieldAllowId(_)
        | Request::PortalLogin
        | Request::Settings(_) => "the control center",
    }
}

/// Whether `error` means "this daemon is older than the flags this request carries": the oldest
/// refusal for any flagged request, and the `visible` word's own for a request with `--visible`.
fn refuses_flags(error: &str, flags: &DmenuFlags) -> bool {
    let flagged = flags.index || flags.password || flags.visible.is_some() || flags.columns;
    (flagged && error == OLD_DAEMON_REFUSAL)
        || (flags.visible.is_some() && error == NO_VISIBLE_REFUSAL)
        || (flags.columns && error == NO_COLUMNS_REFUSAL)
}

/// The newest flag `flags` carries, the one to name: an older daemon lacks it first.
fn newest_flag(flags: &DmenuFlags) -> &'static str {
    if flags.columns {
        "--columns"
    } else if flags.visible.is_some() {
        "--visible"
    } else if flags.index {
        "--index"
    } else {
        "--password"
    }
}
