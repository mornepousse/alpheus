use super::*;
use alpheus_common::launcher_ipc::PopupVerb;
use std::os::unix::ffi::OsStringExt;

fn args(a: &[&str]) -> Vec<OsString> {
    a.iter().map(|s| OsString::from(*s)).collect()
}

#[test]
fn accepted_invocations() {
    assert_eq!(parse_args(&args(&[])), Ok(Invocation::Toggle));
    assert_eq!(parse_args(&args(&["--toggle"])), Ok(Invocation::Toggle));
    assert_eq!(parse_args(&args(&["--close"])), Ok(Invocation::Close));
    assert_eq!(parse_args(&args(&["--dmenu"])), Ok(Invocation::Dmenu { prompt: None, flags: DmenuFlags::default() }));
    for a in [
        &["--dmenu", "--prompt", "Pick: "][..],
        &["--prompt", "Pick: ", "--dmenu"],
        &["--dmenu", "--prompt=Pick: "],
        &["-p", "Pick: ", "--dmenu"],
    ] {
        assert_eq!(parse_args(&args(a)), Ok(Invocation::Dmenu { prompt: Some("Pick: ".into()), flags: DmenuFlags::default() }), "{a:?}");
    }
    assert_eq!(
        parse_args(&args(&["--dmenu", "--prompt", ""])),
        Ok(Invocation::Dmenu { prompt: Some(String::new()), flags: DmenuFlags::default() })
    );
    assert_eq!(
        parse_args(&args(&["--dmenu", "-p", "-x"])),
        Ok(Invocation::Dmenu { prompt: Some("-x".into()), flags: DmenuFlags::default() })
    );
    assert_eq!(parse_args(&args(&["-h"])), Ok(Invocation::Help));
    assert_eq!(parse_args(&args(&["--help"])), Ok(Invocation::Help));
    assert_eq!(parse_args(&args(&["--dnd", "on"])), Ok(Invocation::Dnd(DndVerb::On, None)));
    assert_eq!(parse_args(&args(&["--dnd", "off"])), Ok(Invocation::Dnd(DndVerb::Off, None)));
    assert_eq!(parse_args(&args(&["--dnd", "toggle"])), Ok(Invocation::Dnd(DndVerb::Toggle, None)));
    assert_eq!(parse_args(&args(&["--clear-notifications"])), Ok(Invocation::ClearNotifications));
    assert_eq!(parse_args(&args(&["--failed-refresh"])), Ok(Invocation::FailedRefresh));
    assert_eq!(parse_args(&args(&["--osd", "brightness"])), Ok(Invocation::Osd(OsdVerb::Brightness)));
    assert_eq!(parse_args(&args(&["--calc"])), Ok(Invocation::Calc));
    assert_eq!(parse_args(&args(&["--windows"])), Ok(Invocation::Windows));
    assert_eq!(parse_args(&args(&["--notes"])), Ok(Invocation::Notes));
    assert_eq!(parse_args(&args(&["--clipboard"])), Ok(Invocation::Clipboard));
    assert_eq!(parse_args(&args(&["--clipboard-clear"])), Ok(Invocation::ClipboardClear));
    assert_eq!(parse_args(&args(&["--tools"])), Ok(Invocation::Tools));
    assert_eq!(parse_args(&args(&["--binds"])), Ok(Invocation::Binds));
    assert_eq!(request_of(Invocation::Binds, 0), Ok(Request::Binds));
    assert_eq!(parse_args(&args(&["--kill"])), Ok(Invocation::Kill));
    assert_eq!(request_of(Invocation::Kill, 0), Ok(Request::Kill));
    assert_eq!(parse_args(&args(&["--power"])), Ok(Invocation::Power));
    assert_eq!(parse_args(&args(&["--quick"])), Ok(Invocation::Quick(QuickVerb::Top)));
    assert_eq!(parse_args(&args(&["--quick", "sound"])), Ok(Invocation::Quick(QuickVerb::Sound)));
    assert_eq!(parse_args(&args(&["--quick", "wifi"])), Ok(Invocation::Quick(QuickVerb::Wifi)));
    assert_eq!(parse_args(&args(&["--quick", "bluetooth"])), Ok(Invocation::Quick(QuickVerb::Bluetooth)));
    for (w, v) in [("shield", QuickVerb::Shield), ("dnd", QuickVerb::Dnd), ("battery", QuickVerb::Battery)] {
        assert_eq!(parse_args(&args(&["--quick", w])), Ok(Invocation::Quick(v)), "{w}");
    }
    let dmenu = |index, password| Ok(Invocation::Dmenu { prompt: None, flags: DmenuFlags { index, password, visible: None } });
    assert_eq!(parse_args(&args(&["--dmenu", "--index"])), dmenu(true, false));
    assert_eq!(parse_args(&args(&["--password", "--dmenu"])), dmenu(false, true));
    assert_eq!(parse_args(&args(&["--dmenu", "--index", "--index"])), dmenu(true, false), "repeated, as fuzzel allows");
    let visible = |index, visible| Ok(Invocation::Dmenu { prompt: None, flags: DmenuFlags { index, password: false, visible } });
    assert_eq!(parse_args(&args(&["--dmenu", "--visible", "2"])), visible(false, Some(2)));
    assert_eq!(parse_args(&args(&["--visible=0", "--dmenu"])), visible(false, Some(0)));
    assert_eq!(parse_args(&args(&["--dmenu", "--index", "--visible", "12"])), visible(true, Some(12)));
    for a in [
        &["--dmenu", "--placeholder", "Search"][..],
        &["--dmenu", "--placeholder", "--index"],
        &["--dmenu", "--placeholder="],
        &["--width", "46", "--dmenu", "--lines", "16"],
        &["--dmenu", "--width=50", "--lines=0"],
        &["--dmenu", "--lines", "0", "--lines", "3"],
    ] {
        assert_eq!(parse_args(&args(a)), dmenu(false, false), "{a:?}: accepted, ignored (`--placeholder` takes one argument)");
    }
    assert_eq!(
        parse_args(&args(&["--dmenu", "--placeholder", "x", "-p", "Go: "])),
        Ok(Invocation::Dmenu { prompt: Some("Go: ".into()), flags: DmenuFlags::default() }),
        "the placeholder is not the prompt"
    );
}

#[test]
fn refused_invocations() {
    for (a, needle) in [
        (&["--prompt", "x"][..], "--prompt only goes with --dmenu"),
        (&["--close", "-p", "x"], "--prompt only goes with --dmenu"),
        (&["--index"], "--index only goes with --dmenu"),
        (&["--close", "--password"], "--password only goes with --dmenu"),
        (&["--placeholder", "x"], "--placeholder only goes with --dmenu"),
        (&["--toggle", "--width", "40"], "--width only goes with --dmenu"),
        (&["--lines=3"], "--lines only goes with --dmenu"),
        (&["--dmenu", "--placeholder"], "needs a value"),
        (&["--dmenu", "--width"], "needs a value"),
        (&["--dmenu", "--lines", "many"], "--lines takes a number"),
        (&["--dmenu", "--width=-1"], "--width takes a number"),
        (&["--dmenu", "--index", "--password"], "--password and --index do not go together"),
        (&["--visible", "2"], "--visible only goes with --dmenu"),
        (&["--dmenu", "--visible"], "--visible needs a number"),
        (&["--dmenu", "--visible", "x"], "--visible takes a number"),
        (&["--dmenu", "--visible", "-1"], "--visible takes a number"),
        (&["--dmenu", "--visible", "+2"], "--visible takes a number"),
        (&["--dmenu", "--visible", "1", "--visible", "2"], "--visible given twice"),
        (&["--dmenu", "--password", "--visible", "2"], "--password and --visible do not go together"),
        (&["--password", "--dmenu", "--index", "--index"], "--password and --index do not go together"),
        (&["--dmenu", "--password=*"], "unknown option"),
        (&["--dmenu", "-l", "3"], "unknown option"),
        (&["firefox"], "unknown option"),
        (&["--dmenu", "--dmenu"], "only one of"),
        (&["--toggle", "--close"], "only one of"),
        (&["--quick", "volume"], "unknown option"),
        (&["--quick", "network"], "unknown option"),
        (&["--quick", "power"], "unknown option"),
        (&["--quick", "wifi", "sound"], "unknown option"),
        (&["--quick", "--close"], "only one of"),
        (
            &["--calc", "--toggle"],
            "--quick, --popup, --center, --calc, --windows, --timer, --notes, --clipboard, --clipboard-clear, --tools, --binds, --kill, --power, --shield, --capture, --wallpaper, --read, --dictate, --help",
        ),
        (&["--windows", "--toggle"], "--windows"),
        (&["--notes", "--toggle"], "--notes"),
        (
            &["--clipboard", "--toggle"],
            "--notes, --clipboard, --clipboard-clear, --tools, --binds, --kill, --power, --shield, --capture, --wallpaper, --read, --dictate, --help",
        ),
        (&["--tools", "--power"], "only one of"),
        (&["--binds", "--tools"], "only one of"),
        (&["--binds", "extra"], "unknown option"),
        (&["--tools", "--toggle"], "--tools"),
        (&["--power", "--clipboard"], "only one of"),
        (&["--tools", "extra"], "unknown option"),
        (&["--power", "-p", "x"], "--prompt only goes with --dmenu"),
        (&["--tools", "--visible", "3"], "--visible only goes with --dmenu"),
        (&["--clipboard-clear", "--clipboard"], "only one of"),
        (&["--quick", "sound", "-p", "x"], "--prompt only goes with --dmenu"),
        (&["--help", "--dmenu"], "only one of"),
        (&["--dmenu", "--prompt"], "needs a value"),
        (&["--dmenu", "-p", "a", "-p", "b"], "given twice"),
        (&["--dnd"], "needs on, off or toggle"),
        (&["--dnd", "maybe"], "on, off or toggle"),
        (&["--dnd", "on", "--close"], "only one of"),
        (&["--clear-notifications", "--dnd", "on"], "only one of"),
        (&["--dnd", "on", "-p", "x"], "--prompt only goes with --dmenu"),
        (&["--clear-notifications", "now"], "unknown option"),
        (&["--failed-refresh", "--dnd", "on"], "only one of"),
        (&["--failed-refresh", "now"], "unknown option"),
        (&["--osd"][..], "--osd needs brightness"),
        (&["--osd", "volume"], "--osd takes brightness"),
        (&["--osd", "brightness", "--close"], "only one of"),
        (&["--osd", "brightness", "-p", "x"], "--prompt only goes with --dmenu"),
    ] {
        let e = parse_args(&args(a)).unwrap_err();
        assert!(e.contains(needle), "{a:?}: {e}");
    }
    let long = "x".repeat(MAX_PROMPT + 1);
    assert!(parse_args(&args(&["--dmenu", "-p", &long])).unwrap_err().contains("prompt longer"));
    let bad = vec![OsString::from("--dmenu"), OsString::from("-p"), OsString::from_vec(vec![0xff])];
    assert!(parse_args(&bad).unwrap_err().contains("UTF-8"));
}

/// The daemon unreachable is exit 3 for `--osd` too (the caller's fallback is to
/// show nothing).
#[test]
fn osd_against_no_daemon_exits_3() {
    let socket = std::env::temp_dir().join(format!("alpheus-launch-{}-no-daemon.sock", std::process::id()));
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(&args(&["--osd", "brightness"]), &socket, &mut std::io::empty(), &mut out, &mut err);
    assert_eq!(code, EXIT_UNREACHABLE, "{}", String::from_utf8_lossy(&err));
}

/// Durations as typed, in seconds.
#[test]
fn timer_durations_are_read_as_typed() {
    for (text, secs) in [
        ("90s", 90),
        ("25m", 1500),
        ("1h30m", 5400),
        ("1m30s", 90),
        ("25", 1500),
        ("1h", 3600),
        ("24h", 86_400),
        ("1s", 1),
        ("1h1m1s", 3661),
        ("1440", 86_400),
    ] {
        assert_eq!(parse_timer_duration(text), Some(secs), "{text}");
    }
    for text in ["0s", "24h1s", "m", "1.5m", "30s1m", "", "1h30", "0", "1441", "-5m", "+5m", "1m1m", "5x", "h1", "1 m", "9999999"] {
        assert_eq!(parse_timer_duration(text), None, "{text:?}");
    }
}

/// `--timer`'s words, its duration and its usage errors.
#[test]
fn timer_arguments_are_parsed() {
    for (a, v) in [
        (&["--timer", "start", "25m"][..], TimerVerb::Start(1500)),
        (&["--timer", "toggle"], TimerVerb::Toggle),
        (&["--timer", "pomodoro"], TimerVerb::Pomodoro),
        (&["--timer", "stopwatch"], TimerVerb::Stopwatch),
        (&["--timer", "popup"], TimerVerb::Popup),
        (&["--timer", "skip"], TimerVerb::Skip),
        (&["--timer", "shutdown", "1h30m"], TimerVerb::Shutdown(5400)),
        (&["--timer", "shutdown", "90"], TimerVerb::Shutdown(5400)),
        (&["--timer", "shutdown-cancel"], TimerVerb::ShutdownCancel),
    ] {
        assert_eq!(parse_args(&args(a)), Ok(Invocation::Timer(v)), "{a:?}");
        assert_eq!(request_of(Invocation::Timer(v), 0), Ok(Request::Timer(v)));
    }
    for (a, needle) in [
        (&["--timer"][..], "needs start, pomodoro"),
        (&["--timer", "start"], "needs a duration"),
        (&["--timer", "start", "0s"], "from 1 second to 24 hours"),
        (&["--timer", "start", "25h"], "from 1 second to 24 hours"),
        (&["--timer", "shutdown"], "--timer shutdown needs a duration"),
        (&["--timer", "shutdown", "0s"], "--timer shutdown takes"),
        (&["--timer", "shutdown", "25h"], "--timer shutdown takes"),
        (&["--timer", "nap"], "--timer takes start"),
        (&["--timer", "stop", "--close"], "only one of"),
        (&["--toggle", "--timer", "stop"], "only one of"),
        (&["--timer", "stop", "-p", "x"], "--prompt only goes with --dmenu"),
        (&["--timer", "stop", "now"], "unknown option"),
    ] {
        let e = parse_args(&args(a)).unwrap_err();
        assert!(e.contains(needle), "{a:?}: {e}");
    }
}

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

#[test]
fn shield_words_parse() {
    for v in ShieldVerb::ALL {
        assert_eq!(parse_args(&args(&["--shield", v.word()])), Ok(Invocation::Shield(v)));
    }
    assert_eq!(request_of(Invocation::Shield(ShieldVerb::Status), 0), Ok(Request::Shield(ShieldVerb::Status)));
    for (a, why) in [
        (&["--shield"][..], "--shield needs on, off, toggle, status or allow"),
        (&["--shield", "maybe"], "--shield takes on, off, toggle, status or allow"),
        (&["--shield", "on", "--close"], "only one of"),
        (&["--shield", "on", "-p", "x"], "--prompt only goes with --dmenu"),
    ] {
        let e = parse_args(&args(a)).unwrap_err();
        assert!(e.contains(why), "{a:?}: {e}");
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

#[test]
fn durations() {
    for (text, secs) in [("30m", 1800), ("2h", 7200), ("1h30m", 5400), ("1m", 60), ("24h", 86_400)] {
        assert_eq!(parse_duration(text), Some(secs), "{text}");
    }
    for text in ["0m", "24h1m", "90", "", "h", "1.5h", "-1h", "1m30s"] {
        assert_eq!(parse_duration(text), None, "{text:?}");
    }
}

#[test]
fn clocks() {
    assert_eq!(parse_clock("07:30"), Some((7, 30)));
    assert_eq!(parse_clock("7:30"), Some((7, 30)));
    assert_eq!(parse_clock("23:59"), Some((23, 59)));
    assert_eq!(parse_clock("0:00"), Some((0, 0)));
    for text in ["24:00", "12:60", "1230", "12:3", "", ":30", "+1:30"] {
        assert_eq!(parse_clock(text), None, "{text:?}");
    }
}

#[test]
fn timed_dnd_invocations() {
    assert_eq!(parse_args(&args(&["--dnd", "on", "--for", "30m"])), Ok(Invocation::Dnd(DndVerb::On, Some(EndArg::For(1800)))));
    assert_eq!(parse_args(&args(&["--dnd", "on", "--for=30m"])), Ok(Invocation::Dnd(DndVerb::On, Some(EndArg::For(1800)))));
    assert_eq!(parse_args(&args(&["--for", "30m", "--dnd", "on"])), Ok(Invocation::Dnd(DndVerb::On, Some(EndArg::For(1800)))));
    assert_eq!(parse_args(&args(&["--dnd", "on", "--until", "07:30"])), Ok(Invocation::Dnd(DndVerb::On, Some(EndArg::Until(7, 30)))));
    assert_eq!(parse_args(&args(&["--dnd", "on", "--until=7:30"])), Ok(Invocation::Dnd(DndVerb::On, Some(EndArg::Until(7, 30)))));
    assert_eq!(parse_args(&args(&["--dnd", "on"])), Ok(Invocation::Dnd(DndVerb::On, None)));
    let refusals: [(&[&str], &str); 8] = [
        (&["--dnd", "on", "--for", "0m"], "--for takes 1m to 24h, like 30m, 2h or 1h30m, not \"0m\""),
        (&["--dnd", "on", "--until", "25:00"], "--until takes a local time HH:MM, not \"25:00\""),
        (&["--dnd", "off", "--for", "30m"], "--for only goes with --dnd on"),
        (&["--dnd", "toggle", "--until", "07:30"], "--until only goes with --dnd on"),
        (&["--for", "30m"], "--for only goes with --dnd on"),
        (&["--until", "07:30"], "--until only goes with --dnd on"),
        (&["--dnd", "on", "--for", "30m", "--until", "07:30"], "--for and --until do not go together"),
        (&["--dnd", "on", "--for"], "--for needs a duration"),
    ];
    for (a, message) in refusals {
        assert_eq!(parse_args(&args(a)), Err(message.to_string()), "{a:?}");
    }
}

#[test]
fn request_of_converts_the_end() {
    assert_eq!(request_of(Invocation::Dnd(DndVerb::On, Some(EndArg::For(60))), 0), Ok(Request::DndOn(DndEnd::For(60))));
    assert_eq!(request_of(Invocation::Dnd(DndVerb::Off, None), 0), Ok(Request::Dnd(DndVerb::Off)));
    assert_eq!(request_of(Invocation::Dnd(DndVerb::On, None), 0), Ok(Request::Dnd(DndVerb::On)));
    let now = 1_763_000_000;
    match request_of(Invocation::Dnd(DndVerb::On, Some(EndArg::Until(7, 30))), now) {
        Ok(Request::DndOn(DndEnd::Until(t))) => assert!(t as i64 > now && t as i64 <= now + 90_000, "{t}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(request_of(Invocation::Toggle, 0), Ok(Request::Toggle));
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

#[test]
fn center_options_need_center() {
    assert!(parse_args(&args(&["--tool", "network"])).unwrap_err().contains("only goes with --center"));
    assert!(parse_args(&args(&["--preset", "boot"])).unwrap_err().contains("only goes with --center"));
    assert!(parse_args(&args(&["--toggle", "--tool", "network"])).unwrap_err().contains("only goes with --center"));
    assert!(parse_args(&args(&["--center", "--tool"])).unwrap_err().contains("needs"));
}

#[test]
fn preset_and_tool_do_not_go_together() {
    let err = parse_args(&args(&["--center", "diagnostics", "--preset", "boot", "--tool", "network"])).unwrap_err();
    assert!(err.contains("--preset") && err.contains("--tool"), "{err}");
    assert!(parse_args(&args(&["--center", "x", "--tool", "Bad"])).is_err(), "the word's shape is checked");
    assert!(parse_args(&args(&["--center", "x", "--tool", "a", "--tool", "b"])).is_err());
}

/// What a request's refusal by a daemon too old looks like on the wire (`socket::describe`).
fn old_daemon_answer(request: &Request, error: &str) -> (i32, String) {
    let mut err = Vec::new();
    let code = reply_to_exit(request, Reply::Error(error.into()), &[], &mut Vec::new(), &mut err);
    (code, String::from_utf8_lossy(&err).into_owned())
}

/// A daemon that has never heard of the verb answers an unknown request: exit 3, naming the option.
#[test]
fn an_unknown_request_exits_3_naming_the_option() {
    for (request, option) in [
        (Request::Calc, "--calc"),
        (Request::Notes, "--notes"),
        (Request::Quick(QuickVerb::Top), "--quick"),
        (Request::Timer(TimerVerb::Stop), "--timer"),
        (Request::Timer(TimerVerb::Shutdown(60)), "--timer"),
        (Request::Kill, "--kill"),
        (Request::Capture(CaptureVerb::Full), "--capture"),
        (Request::Wallpaper(WallpaperVerb::Next), "--wallpaper"),
        (Request::Read(ReadVerb::Stop), "--read"),
        (Request::Dictate(DictateVerb::Toggle), "--dictate"),
        (Request::Center(CenterAsk::default()), "--center"),
        (Request::Shield(ShieldVerb::On), "--shield"),
    ] {
        let word = option.trim_start_matches("--");
        let (code, err) = old_daemon_answer(&request, &format!("malformed request: unknown request \"{word}\""));
        assert_eq!(code, EXIT_UNREACHABLE, "{request:?}");
        assert!(err.contains(&format!("`{option}`")) && err.contains("older"), "{err}");
    }
    // The timed do-not-disturb, an unknown request "dnd" to a daemon that knows only `dnd <word>`,
    // and a displays verb name the flag they lack.
    let dnd = "malformed request: unknown request \"dnd\"";
    assert!(old_daemon_answer(&Request::DndOn(DndEnd::For(60)), dnd).1.contains("`--dnd on --for`"));
    assert!(old_daemon_answer(&Request::DndOn(DndEnd::Until(1_763_229_600)), dnd).1.contains("`--dnd on --until`"));
    let (code, err) = old_daemon_answer(&Request::OutputsKeep, "malformed request: unknown request \"outputs-keep\"");
    assert!(code == EXIT_UNREACHABLE && err.contains("`displays`"), "{err}");
}

/// A daemon that has the verb but not this word of it answers an unknown word: exit 3 too.
#[test]
fn an_unknown_word_exits_3_naming_the_option() {
    for (request, kind, word, option) in [
        (Request::Quick(QuickVerb::Sound), "quick", "sound", "--quick"),
        (Request::Timer(TimerVerb::Pause), "timer", "pause", "--timer"),
        (Request::Capture(CaptureVerb::AreaSave), "capture", "area-save", "--capture"),
        (Request::Shield(ShieldVerb::Allow), "shield", "allow", "--shield"),
        (Request::Read(ReadVerb::Area), "read", "area", "--read"),
        (Request::Dictate(DictateVerb::Cancel), "dictate", "cancel", "--dictate"),
    ] {
        let (code, err) = old_daemon_answer(&request, &format!("malformed request: unknown {kind} word \"{word}\""));
        assert_eq!(code, EXIT_UNREACHABLE, "{request:?}");
        assert!(err.contains(&format!("`{option}`")), "{err}");
    }
}

/// A daemon's own refusals, even a malformed request that is not an unknown one, keep exit 2 and
/// their text.
#[test]
fn another_daemon_error_keeps_its_own_exit() {
    for (request, error) in [
        (Request::Quick(QuickVerb::Sound), "no [quick] session command is set"),
        (Request::Timer(TimerVerb::Pause), "the timer module is not in modules"),
        (Request::Calc, "malformed request: header too long"),
        (Request::Calc, "malformed request: unknown thing \"calc\""),
    ] {
        let (code, err) = old_daemon_answer(&request, error);
        assert_eq!(code, EXIT_ERROR, "{error}");
        assert!(err.contains(error), "{err}");
        assert!(!err.contains("older"), "{err}");
    }
}

/// Every `--read` word parses to its verb, and any other word is refused naming the choices.
#[test]
fn every_read_word_parses() {
    for v in ReadVerb::ALL {
        assert_eq!(parse_args(&args(&["--read", v.word()])), Ok(Invocation::Read(v)));
        assert_eq!(request_of(Invocation::Read(v), 0), Ok(Request::Read(v)));
    }
    let e = parse_args(&args(&["--read", "loudly"])).unwrap_err();
    assert!(e.contains("selection") && e.contains("slower"), "{e}");
    assert!(parse_args(&args(&["--read"])).unwrap_err().contains("needs"), "the word is required");
    assert!(parse_args(&args(&["--read", "stop", "--toggle"])).unwrap_err().contains("--read"), "one verb at a time");
    assert!(USAGE.contains("--read selection") && USAGE.contains("--dictate"));
}

/// `--dictate` alone toggles; `cancel` is the one word; anything else is refused naming it.
#[test]
fn dictate_alone_is_toggle_and_cancel_is_a_word() {
    assert_eq!(parse_args(&args(&["--dictate"])), Ok(Invocation::Dictate(DictateVerb::Toggle)));
    assert_eq!(parse_args(&args(&["--dictate", "cancel"])), Ok(Invocation::Dictate(DictateVerb::Cancel)));
    let e = parse_args(&args(&["--dictate", "now"])).unwrap_err();
    assert!(e.contains("cancel") && e.contains("now"), "{e}");
    assert!(parse_args(&args(&["--dictate", "--toggle"])).unwrap_err().contains("only one of"), "an option is not a word");
    assert_eq!(request_of(Invocation::Dictate(DictateVerb::Toggle), 0), Ok(Request::Dictate(DictateVerb::Toggle)));
}

/// An older daemon's refusal names the voice options (a current daemon's own refusals are the
/// generic exit 2, covered with the other verbs).
#[test]
fn an_older_daemon_names_the_voice_options() {
    for (request, word, option) in
        [(Request::Read(ReadVerb::Selection), "read", "--read"), (Request::Dictate(DictateVerb::Toggle), "dictate", "--dictate")]
    {
        let (code, err) = old_daemon_answer(&request, &format!("malformed request: unknown request \"{word}\""));
        assert_eq!(code, EXIT_UNREACHABLE);
        assert!(err.contains(&format!("`{option}`")), "{err}");
    }
}

/// `--read sample` reaches a daemon that predates it as an unknown read word: exit 3, naming the option.
#[test]
fn an_older_daemon_does_not_know_read_sample() {
    assert_eq!(parse_args(&args(&["--read", "sample"])), Ok(Invocation::Read(ReadVerb::Sample)));
    assert!(parse_args(&args(&["--read", "loudly"])).unwrap_err().contains("sample"), "the usage error names it");
    assert!(USAGE.contains("--read sample"), "the usage says it");
    let (code, err) = old_daemon_answer(&Request::Read(ReadVerb::Sample), "malformed request: unknown read word \"sample\"");
    assert_eq!(code, EXIT_UNREACHABLE);
    assert!(err.contains("`--read`"), "{err}");
}

#[test]
fn parse_popup() {
    for v in PopupVerb::ALL {
        assert_eq!(parse_args(&args(&["--popup", v.word()])), Ok(Invocation::Popup(v)), "{v:?}");
        assert_eq!(request_of(Invocation::Popup(v), 0), Ok(Request::Popup(v)));
    }
}

#[test]
fn popup_needs_a_word() {
    for a in [&["--popup"][..], &["--popup", "--close"]] {
        let e = parse_args(&args(a)).unwrap_err();
        assert!(e.contains("--popup needs"), "{e}");
    }
}

#[test]
fn popup_unknown_word_is_refused() {
    for w in ["quick", "wifi", "Media", ""] {
        let e = parse_args(&args(&["--popup", w])).unwrap_err();
        assert!(e.contains("unknown option"), "{e}");
    }
}

#[test]
fn popup_goes_alone() {
    for other in ["--power", "--close", "--quick"] {
        let e = parse_args(&args(&["--popup", "media", other])).unwrap_err();
        assert!(e.contains("only one of"), "{e}");
        let e = parse_args(&args(&[other, "--popup", "media"])).unwrap_err();
        assert!(e.contains("only one of"), "{e}");
    }
}

#[test]
fn usage_lists_popup() {
    assert!(USAGE.contains("--popup <module>"));
    for v in PopupVerb::ALL {
        assert!(USAGE.contains(v.word()), "{v:?}");
    }
}

#[test]
fn an_older_daemon_refuses_popup_with_exit_3() {
    let (code, err) = old_daemon_answer(&Request::Popup(PopupVerb::Media), "malformed request: unknown request \"popup\"");
    assert!(code == EXIT_UNREACHABLE && err.contains("`--popup`") && err.contains("older"), "{err}");
}
