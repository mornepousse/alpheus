//! The command line read: what is accepted, what is refused and why.

use super::support::args;
use crate::args::end_arg::EndArg;
use crate::args::invocation::{Invocation, request_of};
use crate::args::parse::parse_args;
use crate::args::usage::USAGE;
use alpheus_ipc::launcher_ipc::dmenu_flags::DmenuFlags;
use alpheus_ipc::launcher_ipc::limits::MAX_PROMPT;
use alpheus_ipc::launcher_ipc::request::Request;
use alpheus_ipc::launcher_ipc::verbs::bar::BarVerb;
use alpheus_ipc::launcher_ipc::verbs::dnd::DndVerb;
use alpheus_ipc::launcher_ipc::verbs::osd::OsdVerb;
use alpheus_ipc::launcher_ipc::verbs::popup::PopupVerb;
use alpheus_ipc::launcher_ipc::verbs::quick::QuickVerb;
use alpheus_ipc::launcher_ipc::verbs::shield::ShieldVerb;
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;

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
    assert_eq!(
        parse_args(&args(&["--osd", "show", "--level", "70", "--icon", "B"])),
        Ok(Invocation::OsdShow(alpheus_ipc::launcher_ipc::verbs::osd_show::OsdShow::Level { icon: Some('B'), percent: 70 }))
    );
    assert_eq!(
        parse_args(&args(&["--osd", "show", "--label=WireGuard", "--word=on", "--icon=W"])),
        Ok(Invocation::OsdShow(alpheus_ipc::launcher_ipc::verbs::osd_show::OsdShow::Text {
            icon: Some('W'),
            label: "WireGuard".into(),
            word: "on".into(),
        }))
    );
    assert!(parse_args(&args(&["--osd", "show"])).is_err(), "needs --level or --label");
    assert!(parse_args(&args(&["--osd", "show", "--level", "101"])).is_err(), "over 100");
    assert!(parse_args(&args(&["--osd", "show", "--level", "50", "--label", "x"])).is_err(), "level and label clash");
    assert!(parse_args(&args(&["--level", "50"])).is_err(), "--level only goes with --osd show");
    assert_eq!(
        parse_args(&args(&["--custom", "weather", "--icon=W", "--text=18C", "--hue=cyan", "--tooltip=Clear", "--ttl=1800"])),
        Ok(Invocation::Custom(alpheus_ipc::launcher_ipc::verbs::custom::CustomVerb::Set {
            id: "weather".into(),
            icon: Some('W'),
            text: "18C".into(),
            hue: Some(alpheus_ipc::launcher_ipc::verbs::custom::CustomHue::Cyan),
            tooltip: "Clear".into(),
            ttl: Some(1800),
        }))
    );
    assert_eq!(
        parse_args(&args(&["--custom", "weather", "--clear"])),
        Ok(Invocation::Custom(alpheus_ipc::launcher_ipc::verbs::custom::CustomVerb::Clear { id: "weather".into() }))
    );
    assert!(parse_args(&args(&["--custom", "weather"])).is_err(), "needs --text, --icon or --clear");
    assert!(parse_args(&args(&["--custom", "weather", "--clear", "--text", "x"])).is_err(), "--clear clashes with --text");
    assert!(parse_args(&args(&["--custom", "BAD", "--text", "x"])).is_err(), "uppercase id refused");
    assert!(parse_args(&args(&["--text", "x"])).is_err(), "--text only goes with --custom");
    assert!(parse_args(&args(&["--icon", "W"])).is_err(), "--icon needs --osd show or --custom");
    assert_eq!(parse_args(&args(&["--bar", "toggle"])), Ok(Invocation::Bar(BarVerb::Toggle)));
    assert_eq!(parse_args(&args(&["--bar", "show"])), Ok(Invocation::Bar(BarVerb::Show)));
    assert_eq!(parse_args(&args(&["--bar", "hide"])), Ok(Invocation::Bar(BarVerb::Hide)));
    assert!(parse_args(&args(&["--bar"])).unwrap_err().contains("needs"));
    assert!(parse_args(&args(&["--bar", "sideways"])).unwrap_err().contains("toggle, show or hide"));
    assert!(parse_args(&args(&["--bar", "hide", "--toggle"])).unwrap_err().contains("--bar"));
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
    let dmenu =
        |index, password| Ok(Invocation::Dmenu { prompt: None, flags: DmenuFlags { index, password, visible: None, columns: false } });
    assert_eq!(parse_args(&args(&["--dmenu", "--index"])), dmenu(true, false));
    assert_eq!(parse_args(&args(&["--password", "--dmenu"])), dmenu(false, true));
    assert_eq!(parse_args(&args(&["--dmenu", "--index", "--index"])), dmenu(true, false), "repeated, as fuzzel allows");
    let visible =
        |index, visible| Ok(Invocation::Dmenu { prompt: None, flags: DmenuFlags { index, password: false, visible, columns: false } });
    assert_eq!(parse_args(&args(&["--dmenu", "--visible", "2"])), visible(false, Some(2)));
    assert_eq!(parse_args(&args(&["--visible=0", "--dmenu"])), visible(false, Some(0)));
    assert_eq!(parse_args(&args(&["--dmenu", "--index", "--visible", "12"])), visible(true, Some(12)));
    let columns = DmenuFlags { columns: true, ..DmenuFlags::default() };
    assert_eq!(parse_args(&args(&["--columns", "--dmenu"])), Ok(Invocation::Dmenu { prompt: None, flags: columns }));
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
        (&["--columns"], "--columns only goes with --dmenu"),
        (&["--dmenu", "--password", "--columns"], "--password and --columns do not go together"),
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
            "--quick, --popup, --center, --calc, --windows, --timer, --notes, --notes-append, --clipboard, --clipboard-clear, --tools, --binds, --kill, --power, --shield, --capture, --wallpaper, --help",
        ),
        (&["--windows", "--toggle"], "--windows"),
        (&["--notes", "--toggle"], "--notes"),
        (
            &["--clipboard", "--toggle"],
            "--notes, --notes-append, --clipboard, --clipboard-clear, --tools, --binds, --kill, --power, --shield, --capture, --wallpaper, --help",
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

/// The voice options were removed with the feature (2026-12-23): they are refused like any option
/// the program does not know, before anything is sent.
#[test]
fn the_removed_voice_options_are_unknown() {
    for old in [&["--read", "selection"][..], &["--dictate"], &["--dictate", "cancel"]] {
        let (said, any) = (parse_args(&args(old)).unwrap_err(), parse_args(&args(&["--no-such-option"])).unwrap_err());
        assert_eq!(said.replace(old[0], "--no-such-option"), any, "{old:?}");
    }
    assert!(!USAGE.contains("--read") && !USAGE.contains("--dictate"));
}

#[test]
fn notes_append_parses_text_inline_and_stdin_and_enforces_bounds() {
    use alpheus_ipc::launcher_ipc::limits::MAX_NOTES_APPEND;
    assert_eq!(
        parse_args(&args(&["--notes-append", "buy milk"])),
        Ok(Invocation::NotesAppend { text: Some("buy milk".into()), tag: None })
    );
    assert_eq!(parse_args(&args(&["--notes-append=buy milk"])), Ok(Invocation::NotesAppend { text: Some("buy milk".into()), tag: None }));
    assert_eq!(parse_args(&args(&["--notes-append", "-"])), Ok(Invocation::NotesAppend { text: None, tag: None }));
    assert_eq!(parse_args(&args(&["--notes-append=-"])), Ok(Invocation::NotesAppend { text: None, tag: None }));
    assert_eq!(
        parse_args(&args(&["--notes-append", "buy milk", "--tag", "#home/shop"])),
        Ok(Invocation::NotesAppend { text: Some("buy milk".into()), tag: Some("home/shop".into()) })
    );
    assert_eq!(
        parse_args(&args(&["--tag=work", "--notes-append", "-"])),
        Ok(Invocation::NotesAppend { text: None, tag: Some("work".into()) })
    );
    assert!(parse_args(&args(&["--tag", "work"])).is_err(), "--tag needs --notes-append");
    assert!(parse_args(&args(&["--notes-append", "hi", "--tag", "123"])).is_err(), "tag starts with letter");
    assert!(parse_args(&args(&["--notes-append", "hi", "--tag", "a/"])).is_err(), "no trailing slash");
    assert!(parse_args(&args(&["--notes-append"])).is_err());
    assert!(parse_args(&args(&["--notes-append", ""])).is_err());
    let huge = "x".repeat(MAX_NOTES_APPEND + 1);
    assert!(parse_args(&args(&["--notes-append", &huge])).is_err());
    assert!(parse_args(&args(&["--notes-append", "hi", "--notes"])).is_err());
}
