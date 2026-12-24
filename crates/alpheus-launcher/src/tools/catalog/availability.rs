//! `Availability`, whether a built-in is shown, dim or hidden.

use crate::tools::catalog::blocked::Blocked;
use crate::tools::catalog::builtin::Builtin;
use crate::tools::catalog::builtin::builtin_action::BuiltinAction;
use crate::tools::catalog::clip::Clip;
use crate::tools::catalog::context::Context;
use crate::tools::catalog::program::Program;
use alpheus_common::launcher_ipc::verbs::capture::CaptureVerb;
use alpheus_common::launcher_ipc::verbs::popup::PopupVerb;
use alpheus_common::launcher_ipc::verbs::quick::QuickVerb;
use alpheus_config::panels::toggle::Toggle;

/// How a built-in row shows: ready, dim with its reason, or not at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Availability {
    Shown,
    Dim(Blocked),
    Hidden,
}

/// How the row of capture `verb` shows, the compositor having screencopy: a row whose external tool
/// is off or missing dims, the two "Record" rows hide while a recording runs (one at a time), and
/// "Stop recording" shows only then.
fn capture_availability(verb: CaptureVerb, c: &Context) -> Availability {
    let tool = |p: Program, key: &'static str| match p {
        Program::Ready => Availability::Shown,
        Program::Unset => Availability::Dim(Blocked::Off(key)),
        Program::Missing(program) => Availability::Dim(Blocked::missing(program)),
    };
    match verb {
        CaptureVerb::Full | CaptureVerb::Area | CaptureVerb::AreaSave | CaptureVerb::Pick => Availability::Shown,
        CaptureVerb::Annotate => tool(c.annotate, "annotate"),
        CaptureVerb::Ocr => tool(c.ocr, "ocr"),
        CaptureVerb::Record | CaptureVerb::RecordArea if c.recording => Availability::Hidden,
        CaptureVerb::Record | CaptureVerb::RecordArea => tool(c.record, "record"),
        CaptureVerb::Stop if c.recording => Availability::Shown,
        // The debug selector has no row.
        CaptureVerb::Stop | CaptureVerb::Select => Availability::Hidden,
    }
}

/// Shown when `ok`, else dim for `why`.
fn dim_unless(ok: bool, why: Blocked) -> Availability {
    if ok { Availability::Shown } else { Availability::Dim(why) }
}

/// How `b` shows under `c`. Only the rows a setting or a program turns on dim (docs/decisions.md,
/// "A Tools row that cannot run shows dim with its reason"); one that waits on a state, the
/// compositor, a module or the user's own command hides.
pub fn availability(b: &Builtin, c: &Context) -> Availability {
    match b.action {
        BuiltinAction::Capture(verb) if c.captures => capture_availability(verb, c),
        BuiltinAction::Clipboard => match c.clipboard {
            Clip::Ready => Availability::Shown,
            Clip::Off => Availability::Dim(Blocked::ClipboardOff),
            Clip::NoProtocol => Availability::Dim(Blocked::NoProtocol),
        },
        BuiltinAction::Wallpaper => dim_unless(c.wallpaper, Blocked::Folder),
        _ if shown(b, c) => Availability::Shown,
        _ => Availability::Hidden,
    }
}

/// Whether `b` shows, ready, under `c`.
pub fn shown(b: &Builtin, c: &Context) -> bool {
    match b.action {
        BuiltinAction::Quick(QuickVerb::Shield) => c.shield,
        BuiltinAction::Quick(_) => c.quick,
        BuiltinAction::Dnd | BuiltinAction::Popup(PopupVerb::Notifications) => c.notifications,
        BuiltinAction::Toggle(Toggle::KeepAwake) => c.keep_awake,
        BuiltinAction::Toggle(Toggle::NightLight) => c.night_light,
        BuiltinAction::WifiQr => c.wifi_qr,
        // Only the diagnostics tab is conditional, and it is the one with a hook.
        BuiltinAction::Tab => b.id != "tab.diagnostics" || c.diagnostics,
        // Reload: with no `[tools] reload` the daemon starts itself again (`run_builtin`).
        BuiltinAction::Notes | BuiltinAction::Emoji | BuiltinAction::UsbEvents | BuiltinAction::Kill | BuiltinAction::Reload => true,
        BuiltinAction::Timer => c.timer,
        BuiltinAction::Shutdown => c.shutdown,
        BuiltinAction::Clipboard => c.clipboard == Clip::Ready,
        BuiltinAction::Lock => c.lock,
        BuiltinAction::Power => c.session,
        BuiltinAction::Scan => c.nmap,
        BuiltinAction::UsbReset => c.usb_reset,
        BuiltinAction::Preset(_) => c.diagnostics,
        BuiltinAction::Capture(verb) => c.captures && capture_availability(verb, c) == Availability::Shown,
        BuiltinAction::Wallpaper => c.wallpaper,
        BuiltinAction::Binds => c.binds,
        BuiltinAction::Popup(_) => false,
    }
}
