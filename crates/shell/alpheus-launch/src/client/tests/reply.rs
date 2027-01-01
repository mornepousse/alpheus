//! Each reply into its output and exit code, verb by verb.

use super::support::args;
use crate::args::invocation::{Invocation, request_of};
use crate::args::parse::parse_args;
use crate::args::usage::USAGE;
use crate::client::reply::reply_to_exit;
use crate::{EXIT_CANCELLED, EXIT_ERROR, EXIT_OK, EXIT_UNREACHABLE};
use alpheus_ipc::launcher_ipc::reply::Reply;
use alpheus_ipc::launcher_ipc::request::Request;
use alpheus_ipc::launcher_ipc::verbs::bar::BarVerb;
use alpheus_ipc::launcher_ipc::verbs::capture::CaptureVerb;
use alpheus_ipc::launcher_ipc::verbs::center::CenterAsk;
use alpheus_ipc::launcher_ipc::verbs::center::then::CenterThen;
use alpheus_ipc::launcher_ipc::verbs::shield::ShieldVerb;
use alpheus_ipc::launcher_ipc::verbs::wallpaper::WallpaperVerb;

/// A daemon from before `--failed-refresh` refuses the word as an unknown request: exit 3.
#[test]
fn a_daemon_without_failed_refresh_is_too_old() {
    let refusal = "malformed request: unknown request \"failed-refresh\"";
    let mut err = Vec::new();
    assert_eq!(reply_to_exit(&Request::FailedRefresh, Reply::Error(refusal.into()), &[], &mut Vec::new(), &mut err), EXIT_UNREACHABLE);
    assert!(String::from_utf8_lossy(&err).contains("--failed-refresh"), "{}", String::from_utf8_lossy(&err));
    assert_eq!(reply_to_exit(&Request::FailedRefresh, Reply::Error("nope".into()), &[], &mut Vec::new(), &mut Vec::new()), EXIT_ERROR);
    assert_eq!(reply_to_exit(&Request::FailedRefresh, Reply::Done, &[], &mut Vec::new(), &mut Vec::new()), EXIT_OK);
}

/// A daemon from before the clipboard verbs refuses each as an unknown request: exit 3, naming
/// the flag; a current daemon's error (the history is off) stays exit 2.
#[test]
fn a_daemon_without_clipboard_is_too_old() {
    for (request, word, flag) in
        [(Request::Clipboard, "clipboard", "--clipboard"), (Request::ClipboardClear, "clipboard-clear", "--clipboard-clear")]
    {
        let refusal = format!("malformed request: unknown request \"{word}\"");
        let mut err = Vec::new();
        assert_eq!(reply_to_exit(&request, Reply::Error(refusal), &[], &mut Vec::new(), &mut err), EXIT_UNREACHABLE);
        assert!(String::from_utf8_lossy(&err).contains(flag), "{}", String::from_utf8_lossy(&err));
        let mut err = Vec::new();
        let off = "the clipboard history is off ([clipboard] enabled in bar.toml)";
        assert_eq!(reply_to_exit(&request, Reply::Error(off.into()), &[], &mut Vec::new(), &mut err), EXIT_ERROR);
        assert!(String::from_utf8_lossy(&err).contains(off));
        assert_eq!(reply_to_exit(&request, Reply::Done, &[], &mut Vec::new(), &mut Vec::new()), EXIT_OK);
    }
}

/// A daemon from before the Tools menu (or the kill list) refuses `tools`, `kill` and `power` as unknown requests: exit 3,
/// naming the flag; a current daemon's error (no session command) stays exit 2.
#[test]
fn a_daemon_without_tools_and_power_is_too_old() {
    for (request, word, flag) in [
        (Request::Tools, "tools", "--tools"),
        (Request::Binds, "binds", "--binds"),
        (Request::Kill, "kill", "--kill"),
        (Request::Power, "power", "--power"),
    ] {
        let refusal = format!("malformed request: unknown request \"{word}\"");
        let mut err = Vec::new();
        assert_eq!(reply_to_exit(&request, Reply::Error(refusal), &[], &mut Vec::new(), &mut err), EXIT_UNREACHABLE);
        assert!(String::from_utf8_lossy(&err).contains(flag), "{}", String::from_utf8_lossy(&err));
        let mut err = Vec::new();
        let other = "no session command is set ([quick] lock, logout, reboot, poweroff)";
        assert_eq!(reply_to_exit(&request, Reply::Error(other.into()), &[], &mut Vec::new(), &mut err), EXIT_ERROR);
        assert!(String::from_utf8_lossy(&err).contains(other));
        assert_eq!(reply_to_exit(&request, Reply::Done, &[], &mut Vec::new(), &mut Vec::new()), EXIT_OK);
    }
}

/// `status` prints the daemon's text (exit 0 on or off, 2 unknown), the others exit 0
/// on Done; a Cancelled picker is 1; a daemon from before the verb is exit 3, a current daemon's
/// error exit 2.
#[test]
fn shield_replies_map_to_exit_codes() {
    let status = Request::Shield(ShieldVerb::Status);
    for (text, code) in [("Shield: on\nBlocked USB devices: none", EXIT_OK), ("Shield: off", EXIT_OK), ("Shield: unknown", EXIT_ERROR)] {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(reply_to_exit(&status, Reply::Shield(text.into()), &[], &mut out, &mut err), code, "{text}");
        assert_eq!(String::from_utf8(out).unwrap(), format!("{text}\n"));
    }
    for v in [ShieldVerb::On, ShieldVerb::Off, ShieldVerb::Toggle, ShieldVerb::Allow] {
        assert_eq!(reply_to_exit(&Request::Shield(v), Reply::Done, &[], &mut Vec::new(), &mut Vec::new()), EXIT_OK);
    }
    let allow = Request::Shield(ShieldVerb::Allow);
    assert_eq!(reply_to_exit(&allow, Reply::Cancelled, &[], &mut Vec::new(), &mut Vec::new()), EXIT_CANCELLED);
    let refusal = "malformed request: unknown request \"shield\"";
    let mut err = Vec::new();
    assert_eq!(reply_to_exit(&allow, Reply::Error(refusal.into()), &[], &mut Vec::new(), &mut err), EXIT_UNREACHABLE);
    assert!(String::from_utf8_lossy(&err).contains("--shield"), "{}", String::from_utf8_lossy(&err));
    let off = "shield is not configured in bar.toml";
    let mut err = Vec::new();
    assert_eq!(reply_to_exit(&allow, Reply::Error(off.into()), &[], &mut Vec::new(), &mut err), EXIT_ERROR);
    assert!(String::from_utf8_lossy(&err).contains(off));
    assert_eq!(reply_to_exit(&allow, Reply::Busy, &[], &mut Vec::new(), &mut Vec::new()), EXIT_ERROR);
}

/// Every `--capture` word parses to its verb, and any other word is refused naming the choices.
#[test]
fn the_verbs_parse_and_an_old_daemon_exits_3() {
    for v in CaptureVerb::ALL {
        assert_eq!(parse_args(&args(&["--capture", v.word()])), Ok(Invocation::Capture(v)));
        assert_eq!(request_of(Invocation::Capture(v), 0), Ok(Request::Capture(v)));
    }
    let e = parse_args(&args(&["--capture", "sideways"])).unwrap_err();
    assert!(e.contains("area-save") && e.contains("record-area"), "{e}");
    assert!(parse_args(&args(&["--capture"])).unwrap_err().contains("needs"));
    // A daemon from before the captures knows no `capture` request; one that has the selector
    // alone refuses each other word as unknown. Both are exit 3, naming the flag.
    for refusal in ["malformed request: unknown request \"capture\"", "malformed request: unknown capture word \"area-save\""] {
        let mut err = Vec::new();
        let request = Request::Capture(CaptureVerb::AreaSave);
        assert_eq!(reply_to_exit(&request, Reply::Error(refusal.into()), &[], &mut Vec::new(), &mut err), EXIT_UNREACHABLE, "{refusal}");
        assert!(String::from_utf8_lossy(&err).contains("--capture"), "{}", String::from_utf8_lossy(&err));
    }
    // A current daemon's own refusals (no screencopy, not yet) are plain errors: exit 2, said.
    let mut err = Vec::new();
    let no_screencopy = "the compositor offers no screencopy";
    let request = Request::Capture(CaptureVerb::Full);
    assert_eq!(reply_to_exit(&request, Reply::Error(no_screencopy.into()), &[], &mut Vec::new(), &mut err), EXIT_ERROR);
    assert!(String::from_utf8_lossy(&err).contains(no_screencopy), "{}", String::from_utf8_lossy(&err));
    assert_eq!(reply_to_exit(&request, Reply::Done, &[], &mut Vec::new(), &mut Vec::new()), EXIT_OK);
}

/// `--wallpaper next` asks the daemon for the folder's next image; the word is required, and a
/// daemon from before the picker exits 3 naming the flag.
#[test]
fn alpheus_launch_parses_wallpaper_next() {
    assert_eq!(parse_args(&args(&["--wallpaper", "next"])), Ok(Invocation::Wallpaper(WallpaperVerb::Next)));
    assert_eq!(request_of(Invocation::Wallpaper(WallpaperVerb::Next), 0), Ok(Request::Wallpaper(WallpaperVerb::Next)));
    assert!(parse_args(&args(&["--wallpaper"])).unwrap_err().contains("needs"), "the word is required");
    assert!(parse_args(&args(&["--wallpaper", "previous"])).unwrap_err().contains("takes next"));
    assert!(parse_args(&args(&["--wallpaper", "next", "--toggle"])).unwrap_err().contains("--wallpaper"), "one verb at a time");
    let request = Request::Wallpaper(WallpaperVerb::Next);
    let mut err = Vec::new();
    let old = "malformed request: unknown request \"wallpaper\"";
    assert_eq!(reply_to_exit(&request, Reply::Error(old.into()), &[], &mut Vec::new(), &mut err), EXIT_UNREACHABLE);
    assert!(String::from_utf8_lossy(&err).contains("--wallpaper"), "{}", String::from_utf8_lossy(&err));
    // A current daemon's refusals are plain errors.
    let mut err = Vec::new();
    assert_eq!(reply_to_exit(&request, Reply::Error("wallpaper is off".into()), &[], &mut Vec::new(), &mut err), EXIT_ERROR);
    assert!(String::from_utf8_lossy(&err).contains("wallpaper is off"));
    assert_eq!(reply_to_exit(&request, Reply::Done, &[], &mut Vec::new(), &mut Vec::new()), EXIT_OK);
    assert!(USAGE.contains("--wallpaper next"));
}

#[test]
fn alpheus_launch_parses_bar_visibility() {
    for v in BarVerb::ALL {
        assert_eq!(parse_args(&args(&["--bar", v.word()])), Ok(Invocation::Bar(v)));
        assert_eq!(request_of(Invocation::Bar(v), 0), Ok(Request::Bar(v)));
    }
    let request = Request::Bar(BarVerb::Toggle);
    let mut err = Vec::new();
    let old = "malformed request: unknown request \"bar\"";
    assert_eq!(reply_to_exit(&request, Reply::Error(old.into()), &[], &mut Vec::new(), &mut err), EXIT_UNREACHABLE);
    assert!(String::from_utf8_lossy(&err).contains("--bar"), "{}", String::from_utf8_lossy(&err));
    assert_eq!(reply_to_exit(&request, Reply::Done, &[], &mut Vec::new(), &mut Vec::new()), EXIT_OK);
    assert!(USAGE.contains("--bar toggle|show|hide"));
}

#[test]
fn center_parses() {
    let ask = |tab: Option<&str>, then: Option<CenterThen>| Invocation::Center(CenterAsk { tab: tab.map(String::from), then });
    assert_eq!(parse_args(&args(&["--center"])), Ok(ask(None, None)));
    assert_eq!(parse_args(&args(&["--center", "sound"])), Ok(ask(Some("sound"), None)));
    assert_eq!(
        parse_args(&args(&["--center", "network", "--tool", "network"])),
        Ok(ask(Some("network"), Some(CenterThen::Tool("network".into()))))
    );
    assert_eq!(
        parse_args(&args(&["--center", "diagnostics", "--preset", "boot"])),
        Ok(ask(Some("diagnostics"), Some(CenterThen::Preset("boot".into()))))
    );
    let request = request_of(ask(Some("sound"), None), 0);
    assert_eq!(request, Ok(Request::Center(CenterAsk { tab: Some("sound".into()), then: None })));
    assert_eq!(reply_to_exit(&request.unwrap(), Reply::Done, &[], &mut Vec::new(), &mut Vec::new()), EXIT_OK);
    assert!(USAGE.contains("--center"));
}
