//! The quick settings panel: sound, radios, Wi-Fi, VPN, power profile, Do Not Disturb.

use super::*;

/// `Mixer…`, three rows under the volume: Enter runs `[quick] mixer` and closes the panel; the log
/// names the row, never the command.
#[test]
#[ignore = "headless sway, grim, dbus-daemon and wtype (nix develop)"]
fn quick_the_mixer_row_runs_its_command_and_closes_the_panel() {
    let (_bus, sway, _hypr, d) = quick_daemon("quick-mixer", "[quick]\nmixer = [\"fake-mixer\", \"--flag\"]\n");
    fake_recorder(&sway, "fake-mixer");
    sway.click(VOLUME_AT.0, VOLUME_AT.1, "button1");
    assert!(d.wait_for("quick shown (rows: volume brightness mic mixer session; sinks: 3)", DELAY), "{:?}", d.log());
    wait_for_the_popup_drawn(&sway, &d);
    keys(&sway, &["Down", "Down", "Down", "Return"]);
    assert!(wait_for_call(&sway, "fake-mixer", "fake-mixer --flag"), "{:?} {:?}", recorded(&sway, "fake-mixer"), d.log());
    assert!(d.wait_for("quick: mixer", DELAY), "{:?}", d.log());
    assert!(d.wait_for("popup closed (activated)", DELAY), "{:?}", d.log());
    assert!(!d.log().iter().any(|l| l.contains("fake-mixer")), "the command never reaches the log: {:?}", d.log());
}

/// The pixels of the panel's volume bar (row 0, its 22 cells), the panel hanging from cell 1.
fn quick_volume_bar(s: &Ppm) -> Vec<[u8; 3]> {
    let ((x0, y), (x1, _)) = (popup_cell(0, u32::from(BAR_START), 0), popup_cell(0, u32::from(BAR_START + BAR - 1), 0));
    (y - 8..y + 8).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter_map(|(x, y)| s.at(x, y)).collect()
}

/// A left click on the volume opens the panel at the volume row; → sets
/// the volume through wpctl (84 % + 5, an absolute level), then ↓ → the brightness through
/// brightnessctl (50 % + 5), on the configured device.
#[test]
#[ignore = "headless sway, grim, dbus-daemon and wtype (nix develop)"]
fn quick_a_click_on_the_volume_opens_the_panel_and_the_arrows_reach_wpctl_and_brightnessctl() {
    let (_bus, sway, _hypr, d) = quick_daemon("quick-open", "");
    sway.click(VOLUME_AT.0, VOLUME_AT.1, "button1");
    assert!(d.wait_for("quick shown (rows: volume brightness mic mixer session; sinks: 3)", DELAY), "{:?}", d.log());
    wait_for_the_popup_drawn(&sway, &d);
    keys(&sway, &["Right"]);
    assert!(
        wait_for_call(&sway, "wpctl", "wpctl set-volume -l 1.0 @DEFAULT_AUDIO_SINK@ 89%"),
        "{:?} {:?}",
        recorded(&sway, "wpctl"),
        d.log()
    );
    // Two → 40 ms apart, inside one window (the fake wpctl moves nothing: from 84 % again
    // once the last window ended): the first goes at once, the second waits, and the timer sends it,
    // 94 %. (wtype's first key needs the lead-in `keys` gives it too.)
    thread::sleep(Duration::from_millis(400));
    assert!(wtype(&sway, &["-s", "300", "-k", "Right", "-s", "40", "-k", "Right"]).success());
    assert!(
        wait_for_call(&sway, "wpctl", "wpctl set-volume -l 1.0 @DEFAULT_AUDIO_SINK@ 94%"),
        "{:?} {:?}",
        recorded(&sway, "wpctl"),
        d.log()
    );
    keys(&sway, &["Down", "Right"]);
    let call = "brightnessctl --class=backlight --device=intel_backlight set 55%";
    assert!(wait_for_call(&sway, "brightnessctl", call), "{:?} {:?}", recorded(&sway, "brightnessctl"), d.log());
    assert!(d.wait_for("quick: brightness 55%", DELAY), "{:?}", d.log());
    keys(&sway, &["Escape"]);
    assert!(d.wait_for("popup closed (escape)", DELAY), "{:?}", d.log());
}

/// The outputs detail lists two sinks (the HDMI output unplugged first); Enter on the one
/// above the default records `wpctl set-default <its id>`.
#[test]
#[ignore = "headless sway, grim, dbus-daemon and wtype (nix develop)"]
fn quick_the_outputs_detail_lists_two_sinks_and_enter_sets_the_default() {
    let (_bus, sway, _hypr, d) = quick_daemon("quick-outputs", "");
    pw_dump_send(&sway.runtime, r#"[{"id":64,"info":null}]"#);
    thread::sleep(Duration::from_millis(500)); // applied by the sound thread: no publication to wait for
    sway.click(VOLUME_AT.0, VOLUME_AT.1, "button1");
    assert!(d.wait_for("quick shown (rows: volume brightness mic mixer session; sinks: 2)", DELAY), "{:?}", d.log());
    wait_for_the_popup_drawn(&sway, &d);
    keys(&sway, &["Return", "Up", "Return"]);
    assert!(
        wait_for_call(&sway, "wpctl", "wpctl set-default 99"),
        "the speaker, above the AG06: {:?} {:?}",
        recorded(&sway, "wpctl"),
        d.log()
    );
    assert!(d.wait_for("quick: default sink 99", DELAY), "{:?}", d.log());
}

/// A pw-dump volume change made elsewhere repaints the open panel.
#[test]
#[ignore = "headless sway, grim, dbus-daemon and wtype (nix develop)"]
fn quick_a_volume_change_elsewhere_repaints_the_open_panel() {
    let (_bus, sway, _hypr, d) = quick_daemon("quick-repaint", "");
    sway.click(VOLUME_AT.0, VOLUME_AT.1, "button1");
    assert!(d.wait_for("quick shown", DELAY), "{:?}", d.log());
    wait_for_the_popup_drawn(&sway, &d);
    let before = quick_volume_bar(&sway.screenshot("HEADLESS-1").expect("grim"));
    pw_dump_send(&sway.runtime, &volume_delta(AG06_SINK, 30, false));
    assert!(sway.wait_for_screen("HEADLESS-1", |s| quick_volume_bar(s) != before), "84 % to 30 %: the bar repainted: {:?}", d.log());
}

/// Without the `osd` module the sound thread never publishes a
/// microphone mute alone; the panel reads the state at open, so a mute made while it was closed
/// shows at the next open, never the stale row.
#[test]
#[ignore = "headless sway, grim, dbus-daemon and wtype (nix develop)"]
fn quick_a_microphone_muted_while_closed_shows_at_the_next_open() {
    let (_bus, sway, _hypr, d) = quick_daemon("quick-mic", "");
    sway.click(VOLUME_AT.0, VOLUME_AT.1, "button1");
    assert!(d.wait_for("quick shown (rows: volume brightness mic mixer session", DELAY), "{:?}", d.log());
    wait_for_the_popup_drawn(&sway, &d);
    let before = quick_panel(&sway.screenshot("HEADLESS-1").expect("grim"));
    keys(&sway, &["Escape"]);
    assert!(d.wait_for("popup closed (escape)", DELAY), "{:?}", d.log());
    pw_dump_send(&sway.runtime, &volume_delta(AG06_SOURCE, 100, true));
    thread::sleep(Duration::from_millis(500)); // applied by the sound thread: nothing published (no osd)
    sway.click(VOLUME_AT.0, VOLUME_AT.1, "button1");
    assert!(d.wait_for_count("quick shown", 2, DELAY), "{:?}", d.log());
    wait_for_the_popup_drawn(&sway, &d); // compared once drawn: never the bare screen under it
    assert!(sway.wait_for_screen("HEADLESS-1", |s| quick_panel(s) != before), "the microphone muted at open: {:?}", d.log());
}

/// With the panel, the right click opens the TUI tab (the left click opens the panel).
#[test]
#[ignore = "headless sway, dbus-daemon (nix develop)"]
fn quick_the_right_click_still_opens_the_tui_tab() {
    let (_bus, sway, _hypr, d) = quick_daemon("quick-right", "");
    // The default click asks the managed window: the terminal (read again at each press) runs
    // `-e alpheus --managed <token> --tab sound`.
    let term = fake_argv_recorder(&sway, "term-rec");
    std::fs::write(sway.runtime.join("config/alpheus/launcher.toml"), format!("terminal = [{:?}, \"-e\"]\n", term.display().to_string()))
        .unwrap();
    sway.click(VOLUME_AT.0, VOLUME_AT.1, "button3");
    assert!(wait_until(|| recorded_argv(&sway, "term-rec").len() == 1), "{:?}", d.log());
    let argv = &recorded_argv(&sway, "term-rec")[0];
    let words: Vec<&str> = argv.iter().map(String::as_str).collect();
    assert_eq!((&words[..3], &words[4..]), (&["-e", "alpheus", "--managed"][..], &["--tab", "sound"][..]), "{argv:?}");
    assert_eq!(d.count("quick shown"), 0, "the right click opens no panel");
}

/// Escape, a second click on the module and a click elsewhere on the bar close it;
/// 0 loop wake-ups while it is open and idle, and once it closed.
#[test]
#[ignore = "headless sway, grim, dbus-daemon and wtype (nix develop)"]
fn quick_escape_and_clicks_close_it_and_nothing_stays_awake() {
    let (_bus, sway, _hypr, d) = quick_daemon("quick-close", "");
    sway.click(VOLUME_AT.0, VOLUME_AT.1, "button1");
    assert!(d.wait_for("quick shown", DELAY), "{:?}", d.log());
    wait_for_the_popup_drawn(&sway, &d);
    assert_at_rest(&d, "open and idle: nothing armed, nothing wakes");
    keys(&sway, &["Escape"]);
    assert!(d.wait_for("popup closed (escape)", DELAY), "{:?}", d.log());
    assert!(d.wait_for_count("keyboard released", 1, DELAY), "{:?}", d.log());
    sway.click(VOLUME_AT.0, VOLUME_AT.1, "button1");
    assert!(d.wait_for_count("quick shown", 2, DELAY), "{:?}", d.log());
    sway.click(VOLUME_AT.0, VOLUME_AT.1, "button1");
    assert!(d.wait_for("popup closed (outside click)", DELAY), "a second click on the module closes it: {:?}", d.log());
    thread::sleep(Duration::from_millis(500));
    assert_eq!(d.count("quick shown"), 2, "closed, not reopened by the same click: {:?}", d.log());
    sway.click(VOLUME_AT.0, VOLUME_AT.1, "button1");
    assert!(d.wait_for_count("quick shown", 3, DELAY), "{:?}", d.log());
    wait_for_the_popup_drawn(&sway, &d);
    sway.click(640, 10, "button1"); // the bar, far from the volume
    assert!(d.wait_for_count("popup closed (outside click)", 2, DELAY), "{:?}", d.log());
    assert_at_rest(&d, "closed: nothing left awake");
}

/// Closing the panel takes the sound thread back to its own scope. Open, a sink unplugged
/// that is not the default changes the list, published and drawn (a wake-up); closed, the same
/// change is no news to the bar (no `osd`: `Scope::Bar`) and wakes nothing.
#[test]
#[ignore = "headless sway, grim, dbus-daemon and wtype (nix develop)"]
fn quick_closed_the_sound_thread_wakes_nothing_for_the_sink_list() {
    let (_bus, sway, _hypr, d) = quick_daemon("quick-scope", "");
    sway.click(VOLUME_AT.0, VOLUME_AT.1, "button1");
    assert!(d.wait_for("quick shown (rows: volume brightness mic mixer session; sinks: 3)", DELAY), "{:?}", d.log());
    wait_for_the_popup_drawn(&sway, &d);
    assert!(wakeups_over_a_batch(&sway, &d, r#"[{"id":64,"info":null}]"#) > 0, "open: the list published: {:?}", d.log());
    keys(&sway, &["Escape"]);
    assert!(d.wait_for("popup closed (escape)", DELAY), "{:?}", d.log());
    assert!(d.wait_for_count("keyboard released", 1, DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_secs(1)); // the close settles (one late wake-up, pw-dump's or not)
    assert_eq!(wakeups_over_a_batch(&sway, &d, r#"[{"id":99,"info":null}]"#), 0, "closed: the base scope, nothing published");
}

/// The verb's panel hangs from the bar's right end: its first row (the volume, its bar lit in the
/// accent) somewhere in the right half, just under the bar.
fn quick_drawn_on_the_right(s: &Ppm) -> bool {
    let accent = rgb(preset("catppuccin").unwrap().dark.accent);
    (29..51).any(|y| (s.width / 2..s.width).any(|x| s.at(x, y) == Some(accent)))
}

/// `alpheus-launch --quick sound` opens the panel under the bar's
/// right end at the volume row; its keys work without a grab; Escape closes it and gives the
/// keyboard back; the verb again closes an open one; nothing stays awake. The bar's keyboard
/// interactivity is read from sway's seat focus: 0 while the bar holds the keyboard (Exclusive),
/// back on the workspace once it is None again (`Input::Keys`' reset on close).
#[test]
#[ignore = "headless sway, grim, dbus-daemon and wtype (nix develop)"]
fn quick_the_verb_toggles_the_panel_and_its_keys_work_without_a_grab() {
    let (_bus, sway, _hypr, d) = quick_daemon("quick-verb", "");
    assert!(wait_until(|| sway.seat_focus().is_some_and(|f| f != 0)), "closed: the bar holds no keyboard");
    assert_eq!(quick_verb(&sway, &["--quick", "sound"]), EXIT_OK);
    assert!(d.wait_for("quick shown (rows: volume", DELAY), "{:?}", d.log());
    assert!(sway.wait_for_screen("HEADLESS-1", quick_drawn_on_the_right), "{:?}", d.log());
    assert!(wait_until(|| sway.seat_focus() == Some(0)), "open: the bar is Exclusive, no grab needed");
    // One continuous wtype (headless sway's only keyboard is its own, gone when it exits): → at
    // 0.4 s, Escape at 1.6 s, the keyboard kept alive for the verb's second round.
    let typist = wtype_spawn(&sway, &["-s", "400", "-k", "Right", "-s", "1200", "-k", "Escape", "-s", "12000"]);
    assert!(
        wait_for_call(&sway, "wpctl", "wpctl set-volume -l 1.0 @DEFAULT_AUDIO_SINK@ 89%"),
        "{:?} {:?}",
        recorded(&sway, "wpctl"),
        d.log()
    );
    assert!(d.wait_for("popup closed (escape)", DELAY), "{:?}", d.log());
    assert!(d.wait_for_count("keyboard released", 1, DELAY), "{:?}", d.log());
    assert!(wait_until(|| sway.seat_focus().is_some_and(|f| f != 0)), "Escape: the bar is back to None");
    assert_eq!(quick_verb(&sway, &["--quick"]), EXIT_OK);
    assert!(d.wait_for_count("quick shown", 2, DELAY), "{:?}", d.log());
    assert!(wait_until(|| sway.seat_focus() == Some(0)), "reopened: Exclusive again");
    thread::sleep(PAST_DEBOUNCE);
    assert_eq!(quick_verb(&sway, &["--quick"]), EXIT_OK);
    assert!(d.wait_for("popup closed (verb)", DELAY), "the verb again closes it: {:?}", d.log());
    assert!(d.wait_for_count("keyboard released", 2, DELAY), "{:?}", d.log());
    assert!(wait_until(|| sway.seat_focus().is_some_and(|f| f != 0)), "the verb again: the bar is back to None");
    drop(typist);
    thread::sleep(Duration::from_secs(1)); // the virtual keyboard's capability going settles
    assert_at_rest(&d, "nothing left awake");
}

/// The verb opens the panel under the bar of the focused output, whichever it is:
/// HEADLESS-2 (the fake Hyprland's own), then HEADLESS-1 once the focus moved. Before the verb,
/// neither screen shows a panel.
#[test]
#[ignore = "headless sway, grim, dbus-daemon (nix develop)"]
fn quick_the_verb_opens_under_the_bar_of_the_focused_output() {
    let (_bus, sway, hypr, d) = quick_daemon_on_outputs("quick-focused", 2, QUICK_BAR, "");
    for output in ["HEADLESS-1", "HEADLESS-2"] {
        let screen = sway.screenshot(output).expect("grim");
        assert!(!quick_drawn_on_the_right(&screen), "{output}: the check bites only if no panel is there yet");
    }
    assert_eq!(quick_verb(&sway, &["--quick", "sound"]), EXIT_OK);
    assert!(d.wait_for("quick shown (rows: volume", DELAY), "{:?}", d.log());
    assert!(sway.wait_for_screen("HEADLESS-2", quick_drawn_on_the_right), "the focused output: {:?}", d.log());
    let other = sway.screenshot("HEADLESS-1").expect("grim");
    assert!(!quick_drawn_on_the_right(&other), "nothing on the other output");
    // The verb again closes it (past the debounce); the focus moves; the verb opens it on the other.
    thread::sleep(PAST_DEBOUNCE);
    assert_eq!(quick_verb(&sway, &["--quick", "sound"]), EXIT_OK);
    assert!(d.wait_for("popup closed (verb)", DELAY), "{:?}", d.log());
    assert!(sway.wait_for_screen("HEADLESS-2", |s| !quick_drawn_on_the_right(s)), "closed: {:?}", d.log());
    hypr.focus("HEADLESS-1");
    assert!(hypr.write("focusedmon>>HEADLESS-1,1\n"));
    // A fixed wait: the daemon logs nothing when its focused output changes and nothing on screen
    // shows it has read the event, so there is no condition to wait on.
    thread::sleep(Duration::from_secs(1));
    assert_eq!(quick_verb(&sway, &["--quick", "sound"]), EXIT_OK);
    assert!(d.wait_for_count("quick shown", 2, DELAY), "{:?}", d.log());
    assert!(sway.wait_for_screen("HEADLESS-1", quick_drawn_on_the_right), "the focus moved: {:?}", d.log());
    let first = sway.screenshot("HEADLESS-2").expect("grim");
    assert!(!quick_drawn_on_the_right(&first), "nothing on the output that lost the focus");
}

/// Hyprland re-fires a press bind, so two verbs back to back are one key press:
/// the second is debounced and the panel stays open; a third, past the window, closes it.
#[test]
#[ignore = "headless sway, dbus-daemon (nix develop)"]
fn quick_a_verb_right_after_the_verb_opened_it_is_debounced() {
    let (_bus, sway, _hypr, d) = quick_daemon("quick-debounce", "");
    assert_eq!(quick_verb(&sway, &["--quick"]), EXIT_OK);
    assert_eq!(quick_verb(&sway, &["--quick"]), EXIT_OK);
    assert!(d.wait_for("quick shown", DELAY), "{:?}", d.log());
    assert!(d.wait_for("quick: toggle debounced", DELAY), "{:?}", d.log());
    assert_eq!(d.count("popup closed"), 0, "still open: {:?}", d.log());
    thread::sleep(PAST_DEBOUNCE);
    assert_eq!(quick_verb(&sway, &["--quick"]), EXIT_OK);
    assert!(d.wait_for("popup closed (verb)", DELAY), "past the window, the verb closes it: {:?}", d.log());
    assert_eq!(d.count("quick shown"), 1, "{:?}", d.log());
}

/// Without `quick` in `modules`, the verb exits 0 and opens nothing.
#[test]
#[ignore = "headless sway, dbus-daemon (nix develop)"]
fn quick_without_the_module_the_verb_exits_0_and_opens_nothing() {
    let (sway, _hypr) = compositor("quick-off", 1);
    let toml = "modules = [\"volume\", \"clock\"]\n";
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(toml), pw_dump: PwDump::Fifo, ..DaemonOptions::default() });
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    assert_eq!(quick_verb(&sway, &["--quick"]), EXIT_OK);
    assert!(d.wait_for("quick: asked, but the quick module is not in modules", DELAY), "{:?}", d.log());
    assert_eq!(d.count("quick shown"), 0);
}

/// The radio rows' keys, on in the test bar (both are on by default; said here so the test reads
/// alone).
const RADIO_ROWS: &str = "[quick]\nkbd_backlight = true\nairplane = true\n";

/// The program `name` resolves to on the daemon's own PATH, read from its environment (this test's
/// child, never the session's daemon), as `which` would: the first folder that holds it.
fn on_the_daemons_path(d: &Daemon, name: &str) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    let environ = std::fs::read(format!("/proc/{}/environ", d.pid())).unwrap();
    let path = environ.split(|b| *b == 0).find_map(|v| v.strip_prefix(b"PATH="))?;
    std::env::split_paths(std::ffi::OsStr::from_bytes(path)).map(|dir| dir.join(name)).find(|p| p.is_file())
}

/// `quick_daemon` with the radio rows' keys, a fake keyboard backlight in the harness's LED folder
/// (`fake::kbd_backlight`, 0 of 2) and a fake rfkill folder (`rfkill0` wlan, `rfkill1` bluetooth,
/// neither blocked), both read when the panel opens. `rfkill` and `brightnessctl` act on the
/// machine: before any key, the daemon's PATH is checked to reach the recorders, and only them.
fn radios_daemon(name: &str) -> (PrivateBus, Sway, FakeHyprland, Daemon) {
    let (bus, sway, hypr, d) = quick_daemon(name, RADIO_ROWS);
    let led = sway.runtime.join("quick-leds/fake::kbd_backlight");
    std::fs::create_dir_all(&led).unwrap();
    std::fs::write(led.join("brightness"), "0\n").unwrap();
    std::fs::write(led.join("max_brightness"), "2\n").unwrap();
    for (entry, kind) in [("rfkill0", "wlan"), ("rfkill1", "bluetooth")] {
        let dir = sway.runtime.join("quick-rfkill").join(entry);
        std::fs::create_dir_all(&dir).unwrap();
        for (file, text) in [("type", kind), ("soft", "0"), ("hard", "0")] {
            std::fs::write(dir.join(file), format!("{text}\n")).unwrap();
        }
    }
    for program in ["rfkill", "brightnessctl"] {
        let found = on_the_daemons_path(&d, program);
        assert_eq!(found, Some(sway.runtime.join("bin").join(program)), "{program}: the recorder, never the machine's");
        let script = std::fs::read_to_string(found.unwrap()).unwrap();
        assert!(script.contains(&format!("Fake {program} of the quick settings tests")), "{script}");
    }
    (bus, sway, hypr, d)
}

/// Opens the panel by the verb (its `n`-th open, at the volume row) and returns how many ↓ reach
/// `row`, from the rows the log names; the bar holds the keyboard once it returns.
fn open_on_row(sway: &Sway, d: &Daemon, n: usize, row: &str) -> usize {
    assert_eq!(quick_verb(sway, &["--quick", "sound"]), EXIT_OK);
    assert!(d.wait_for_count("quick shown (rows: ", n, DELAY), "{:?}", d.log());
    let line = d.log().into_iter().filter(|l| l.contains("quick shown (rows: ")).nth(n - 1).unwrap();
    let rows = line.split("(rows: ").nth(1).unwrap().split(';').next().unwrap();
    let downs = rows.split_whitespace().position(|r| r == row).unwrap_or_else(|| panic!("no {row} row: {line}"));
    assert!(wait_until(|| sway.seat_focus() == Some(0)), "open: the bar is Exclusive");
    downs
}

/// ↓ to `row` (`downs` from `open_on_row`), then `key`.
fn on_row_press(sway: &Sway, downs: usize, key: &'static str) {
    let mut names = vec!["Down"; downs];
    names.push(key);
    keys(sway, &names);
}

/// The keyboard backlight row: → from level 0 of 2 sets level 1 through `brightnessctl` on the LED
/// class and the fake device; the log names the level, never the device. The airplane mode row:
/// Space with Wi-Fi and Bluetooth on blocks the three radio types in one `rfkill` command (the
/// recorders: never the machine's radios). After both (their pacing, settle and re-read timers),
/// the panel closed: the loop never wakes in 5 s, the whole daemon at most 4 times.
#[test]
#[ignore = "headless sway, dbus-daemon and wtype (nix develop)"]
fn the_radio_rows_send_their_commands_and_leave_the_loop_at_rest() {
    let (_bus, sway, _hypr, d) = radios_daemon("quick-radios-rest");
    let downs = open_on_row(&sway, &d, 1, "kbd-backlight");
    on_row_press(&sway, downs, "Right");
    let call = "brightnessctl --class=leds --device=fake::kbd_backlight set 1";
    assert!(wait_for_call(&sway, "brightnessctl", call), "{:?} {:?}", recorded(&sway, "brightnessctl"), d.log());
    assert!(d.wait_for("quick: keyboard backlight 1", DELAY), "{:?}", d.log());
    assert!(!d.log().iter().any(|l| l.contains("fake::")), "the device never reaches the log: {:?}", d.log());
    keys(&sway, &["Escape"]);
    assert!(d.wait_for_count("keyboard released", 1, DELAY), "{:?}", d.log());
    let downs = open_on_row(&sway, &d, 2, "airplane");
    on_row_press(&sway, downs, "space");
    let call = "rfkill block wlan bluetooth wwan";
    assert!(wait_for_call(&sway, "rfkill", call), "{:?} {:?}", recorded(&sway, "rfkill"), d.log());
    assert!(d.wait_for("quick: airplane on", DELAY), "{:?}", d.log());
    assert_eq!(recorded(&sway, "rfkill").len(), 1, "one command: {:?}", recorded(&sway, "rfkill"));
    keys(&sway, &["Escape"]);
    assert!(d.wait_for_count("popup closed (escape)", 2, DELAY), "{:?}", d.log());
    assert!(d.wait_for_count("keyboard released", 2, DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_secs(1)); // wtype's keyboard going settles
    away_from_the_minute();
    thread::sleep(Duration::from_millis(300));
    let (whole, main, ticks) = (d.wakeups(), d.main_thread_wakeups(), d.cpu_ticks());
    thread::sleep(Duration::from_secs(5));
    assert_no_spin(d.cpu_ticks().saturating_sub(ticks), Duration::from_secs(5), "the daemon");
    assert_eq!(d.main_thread_wakeups().saturating_sub(main), 0, "the loop thread at rest: {:?}", d.log());
    // The other threads block on their sources; a stray few is not this feature's (memory.rs bounds
    // the whole daemon the same way).
    let whole = d.wakeups().saturating_sub(whole);
    assert!(whole <= 4, "{whole} whole-daemon wake-ups in 5 s at rest: {:?}", d.log());
}

/// A press on the network module: the first one, from cell 1.
const NETWORK_AT: (u32, u32) = (16, 10);

/// No SSID of the fixture in the daemon's log.
fn no_ssid_logged(d: &Daemon) -> bool {
    !d.log().iter().any(|l| ["Maison-Test", "Bureau-Test", "Cafe-Libre"].iter().any(|s| l.contains(s)))
}

/// Once the Wi-Fi is not followed any more: an access point's change reaches neither the D-Bus thread
/// nor the fake (no call), its rules gone.
fn the_wifi_rules_are_gone(nm: &FakeNetworkManager, d: &Daemon) {
    thread::sleep(Duration::from_secs(1)); // the close reaches the D-Bus thread: its rules removed
    let calls = nm.calls().len();
    let thread_before = d.thread_wakeups("D-Bus").expect("the D-Bus thread");
    nm.change(NmChange::Strength(2, 70));
    thread::sleep(Duration::from_secs(1));
    assert_eq!(nm.calls().len(), calls, "no call: {:?}", &nm.calls()[calls..]);
    assert_eq!(d.thread_wakeups("D-Bus").expect("the D-Bus thread").saturating_sub(thread_before), 0, "the rule gone: asleep");
}

/// A click on the network module opens the panel on the Wi-Fi detail
/// (one rescan); Enter on the saved network, first in the list, records `connection up uuid …`; no
/// SSID reaches the log.
#[test]
#[ignore = "headless sway, grim, dbus-daemon and wtype (nix develop)"]
fn quick_wifi_a_click_on_the_network_opens_the_detail_and_enter_connects_a_saved_network() {
    let (_bus, nm, sway, _hypr, d) = wifi_daemon("quick-wifi-saved");
    sway.click(NETWORK_AT.0, NETWORK_AT.1, "button1");
    assert!(d.wait_for("quick shown", DELAY), "{:?}", d.log());
    assert!(wait_for_call(&sway, "nmcli", "nmcli device wifi rescan"), "{:?} {:?}", recorded(&sway, "nmcli"), d.log());
    assert!(wait_for_the_detail(&nm), "{:?}", nm.calls());
    keys(&sway, &["Return"]);
    let up = format!("nmcli connection up uuid {UUID_HOME}");
    assert!(wait_for_call(&sway, "nmcli", &up), "{:?} {:?}", recorded(&sway, "nmcli"), d.log());
    assert!(d.wait_for("quick: wifi connect (saved)", DELAY), "{:?}", d.log());
    assert!(no_ssid_logged(&d), "never an SSID in the log: {:?}", d.log());
}

/// A new secured network asks for its password; typed and Enter, nmcli
/// gets `--ask device wifi connect Bureau-Test` and the password on its standard input only. The
/// fake NetworkManager then activates, makes a profile, fails: `failed` painted (warn, the
/// selection moved off it first), one log line, and the profile deleted. Closed, nothing stays
/// awake.
#[test]
#[ignore = "headless sway, grim, dbus-daemon and wtype (nix develop)"]
fn quick_wifi_a_new_secured_network_takes_its_password_on_stdin_only_then_fails_and_is_cleaned_up() {
    let (_bus, nm, sway, _hypr, d) = wifi_daemon("quick-wifi-password");
    sway.click(NETWORK_AT.0, NETWORK_AT.1, "button1");
    assert!(wait_for_the_detail(&nm), "{:?} {:?}", nm.calls(), d.log());
    keys(&sway, &["Down", "Return"]);
    assert!(wtype(&sway, &["-s", "300", "fake-pass", "-k", "Return"]).success());
    let ask = "nmcli --ask device wifi connect Bureau-Test";
    assert!(wait_for_call(&sway, "nmcli", ask), "{:?} {:?}", recorded(&sway, "nmcli"), d.log());
    assert!(
        wait_until(|| recorded_stdin(&sway, "nmcli") == b"fake-pass\n"),
        "the password on stdin, a newline after: {:?}",
        String::from_utf8_lossy(&recorded_stdin(&sway, "nmcli"))
    );
    assert!(recorded(&sway, "nmcli").iter().all(|c| !c.contains("fake-pass")), "never an argument");
    assert!(d.wait_for("quick: wifi connect (password)", DELAY), "{:?}", d.log());
    assert!(!d.log().iter().any(|l| l.contains("fake-pass")) && no_ssid_logged(&d), "never in the log: {:?}", d.log());
    // The selection off Bureau-Test, so its tag is drawn in its own colour, not the selection's.
    keys(&sway, &["Up"]);
    thread::sleep(Duration::from_millis(300));
    assert!(!warn_in_the_panel(&sway.screenshot("HEADLESS-1").expect("grim")), "…, connecting: nothing in warn yet");
    nm.change(NmChange::DeviceState(60));
    thread::sleep(Duration::from_millis(300));
    nm.change(NmChange::AddSaved(UUID_NEW.into(), "Bureau-Test".into()));
    assert!(wait_for_the_profile(&nm, 2), "{:?}", nm.calls());
    nm.change(NmChange::DeviceState(120));
    assert!(d.wait_for("quick: wifi connection failed (the activation failed)", DELAY), "{:?}", d.log());
    assert!(sway.wait_for_screen("HEADLESS-1", warn_in_the_panel), "`failed` painted in warn: {:?}", d.log());
    let delete = format!("nmcli connection delete uuid {UUID_NEW}");
    assert!(wait_for_call(&sway, "nmcli", &delete), "{:?} {:?}", recorded(&sway, "nmcli"), d.log());
    keys(&sway, &["Escape", "Escape"]);
    assert!(d.wait_for("popup closed (escape)", DELAY), "{:?}", d.log());
    assert!(d.wait_for_count("keyboard released", 1, DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_secs(1)); // the close settles (wtype's keyboard going, the D-Bus thread's last word)
    assert_at_rest(&d, "closed: the failed mark's timer went with the panel");
}

/// Open, an access point's change is followed; closed with no attempt under
/// way (straight from the detail, a second click on the network module), its rules are gone: the
/// same change reaches neither the D-Bus thread nor the fake (no call), and nothing wakes.
#[test]
#[ignore = "headless sway, grim, dbus-daemon and wtype (nix develop)"]
fn quick_wifi_closed_nothing_follows_the_access_points_and_nothing_wakes() {
    let (_bus, nm, sway, _hypr, d) = wifi_daemon("quick-wifi-rest");
    sway.click(NETWORK_AT.0, NETWORK_AT.1, "button1");
    assert!(wait_for_the_detail(&nm), "{:?} {:?}", nm.calls(), d.log());
    let reads = |nm: &FakeNetworkManager| nm.calls().iter().filter(|c| c.contains("AccessPoint/2 ")).count();
    let before = reads(&nm);
    nm.change(NmChange::Strength(2, 20));
    assert!(wait_until(|| reads(&nm) > before), "open: followed: {:?}", nm.calls());
    sway.click(NETWORK_AT.0, NETWORK_AT.1, "button1");
    assert!(d.wait_for("popup closed (outside click)", DELAY), "{:?}", d.log());
    the_wifi_rules_are_gone(&nm, &d);
    assert_at_rest(&d, "at rest");
}

/// `alpheus-launch --quick wifi` opens the panel on the Wi-Fi detail (its
/// rescan); the verb again closes it.
#[test]
#[ignore = "headless sway, grim, dbus-daemon and wtype (nix develop)"]
fn quick_wifi_the_verb_opens_the_detail() {
    let (_bus, nm, sway, _hypr, d) = wifi_daemon("quick-wifi-verb");
    assert_eq!(quick_verb(&sway, &["--quick", "wifi"]), EXIT_OK);
    assert!(d.wait_for("quick shown", DELAY), "{:?}", d.log());
    assert!(wait_for_call(&sway, "nmcli", "nmcli device wifi rescan"), "{:?} {:?}", recorded(&sway, "nmcli"), d.log());
    assert!(wait_for_the_detail(&nm), "{:?}", nm.calls());
    thread::sleep(PAST_DEBOUNCE);
    assert_eq!(quick_verb(&sway, &["--quick", "wifi"]), EXIT_OK);
    assert!(d.wait_for("popup closed (verb)", DELAY), "{:?}", d.log());
}

/// Opens the detail from the network module and presses Enter on Cafe-Libre (open, not saved:
/// third). When Enter was pressed.
fn a_new_network_attempt(nm: &FakeNetworkManager, sway: &Sway, d: &Daemon) -> Instant {
    sway.click(NETWORK_AT.0, NETWORK_AT.1, "button1");
    assert!(wait_for_the_detail(nm), "{:?} {:?}", nm.calls(), d.log());
    keys(sway, &["Down", "Down", "Return"]);
    assert!(wait_for_call(sway, "nmcli", "nmcli device wifi connect Cafe-Libre"), "{:?} {:?}", recorded(sway, "nmcli"), d.log());
    let entered = Instant::now();
    assert!(d.wait_for("quick: wifi connect (open)", DELAY), "{:?}", d.log());
    entered
}

/// Decision "A Wi-Fi attempt on a new network outlives the quick panel" (docs/decisions.md): the panel closed during an attempt on a new network does not abandon it. The
/// fake NetworkManager makes its profile (seen while the panel was open), then says nothing more:
/// at the 20 s timeout (the panel's one timer, still armed for that attempt alone) the failure is
/// logged once and the profile deleted. Then nothing is read, nothing wakes.
#[test]
#[ignore = "headless sway, grim, dbus-daemon and wtype (nix develop)"]
fn quick_wifi_closed_during_a_failing_new_network_attempt_still_deletes_its_profile() {
    let (_bus, nm, sway, _hypr, d) = wifi_daemon("quick-wifi-follow-fail");
    a_new_network_attempt(&nm, &sway, &d);
    nm.change(NmChange::AddSaved(UUID_NEW.into(), "Cafe-Libre".into()));
    assert!(wait_for_the_profile(&nm, 2), "{:?}", nm.calls());
    close_the_panel(&sway, &d);
    assert_eq!(d.count("quick: wifi connection failed"), 0, "{:?}", d.log());
    assert!(d.wait_for("quick: wifi connection failed (no answer in 20 s)", Duration::from_secs(25)), "{:?}", d.log());
    let delete = format!("nmcli connection delete uuid {UUID_NEW}");
    assert!(wait_for_call(&sway, "nmcli", &delete), "{:?} {:?}", recorded(&sway, "nmcli"), d.log());
    assert!(d.wait_for("quick: wifi delete the failed profile", DELAY), "{:?}", d.log());
    assert_eq!(d.count("quick: wifi connection failed"), 1, "logged once: {:?}", d.log());
    assert!(no_ssid_logged(&d), "{:?}", d.log());
    the_wifi_rules_are_gone(&nm, &d);
    assert_at_rest(&d, "ended: the timer and the follower gone");
}

/// Decision "A Wi-Fi attempt on a new network outlives the quick panel" (docs/decisions.md): the panel reopened from the network module while an attempt
/// is followed takes it back and opens the detail at once (its rescan), with no second attempt and
/// no word to the D-Bus thread (the tap stays on the detail: nothing removed, nothing re-read).
/// The attempt then times out in the reopened panel: one failure line, one delete.
#[test]
#[ignore = "headless sway, grim, dbus-daemon and wtype (nix develop)"]
fn quick_wifi_a_panel_reopened_during_a_followed_attempt_takes_it_back_on_the_detail() {
    let (_bus, nm, sway, _hypr, d) = wifi_daemon("quick-wifi-resume");
    a_new_network_attempt(&nm, &sway, &d);
    nm.change(NmChange::AddSaved(UUID_NEW.into(), "Cafe-Libre".into()));
    assert!(wait_for_the_profile(&nm, 2), "{:?}", nm.calls());
    // The access points' reads: a tap that changed scope reads them again. The reopen's VPN poke
    // makes the D-Bus thread re-read the Wi-Fi at its own scope too (a poke does not say which tap
    // spoke): the device and its wireless properties, never the access points.
    let wifi_reads = |nm: &FakeNetworkManager| nm.calls().iter().filter(|c| c.contains("AccessPoint")).count();
    let calls = wifi_reads(&nm);
    close_the_panel(&sway, &d);
    thread::sleep(Duration::from_millis(500));
    sway.click(NETWORK_AT.0, NETWORK_AT.1, "button1");
    assert!(d.wait_for_count("quick shown", 2, DELAY), "{:?}", d.log());
    let rescans = || recorded(&sway, "nmcli").iter().filter(|c| *c == "nmcli device wifi rescan").count();
    assert!(wait_until(|| rescans() == 2), "the detail opened again: {:?} {:?}", recorded(&sway, "nmcli"), d.log());
    thread::sleep(Duration::from_millis(500));
    assert_eq!(wifi_reads(&nm), calls, "the Wi-Fi tap changed scope: {:?}", nm.calls());
    // The VPN row's reads are done by now: the Wi-Fi tap, on the detail all along, wakes nothing more.
    let woken = d.thread_wakeups("D-Bus").expect("the D-Bus thread");
    thread::sleep(Duration::from_millis(500));
    assert_eq!(d.thread_wakeups("D-Bus").expect("the D-Bus thread").saturating_sub(woken), 0, "the tap never changed scope");
    let connects = || recorded(&sway, "nmcli").iter().filter(|c| c.starts_with("nmcli device wifi connect")).count();
    assert_eq!(connects(), 1, "no second attempt: {:?}", recorded(&sway, "nmcli"));
    assert!(d.wait_for("quick: wifi connection failed (no answer in 20 s)", Duration::from_secs(25)), "{:?}", d.log());
    let delete = format!("nmcli connection delete uuid {UUID_NEW}");
    assert!(wait_for_call(&sway, "nmcli", &delete), "{:?} {:?}", recorded(&sway, "nmcli"), d.log());
    thread::sleep(Duration::from_millis(300));
    assert_eq!(d.count("quick: wifi connection failed"), 1, "{:?}", d.log());
    assert_eq!(recorded(&sway, "nmcli").iter().filter(|c| **c == delete).count(), 1, "one delete");
    assert_eq!(connects(), 1);
    assert!(no_ssid_logged(&d), "{:?}", d.log());
}

/// Decision "A Wi-Fi attempt on a new network outlives the quick panel" (docs/decisions.md): the panel closed during an attempt on a new network that succeeds: the follower
/// hears NetworkManager's word after the close (the profile made, then activated) and ends there,
/// so nothing is deleted and no failure is logged, even past the 20 s timeout; then nothing is
/// read, nothing wakes.
#[test]
#[ignore = "headless sway, grim, dbus-daemon and wtype (nix develop)"]
fn quick_wifi_closed_during_a_successful_new_network_attempt_deletes_nothing() {
    let (_bus, nm, sway, _hypr, d) = wifi_daemon("quick-wifi-follow-ok");
    let entered = a_new_network_attempt(&nm, &sway, &d);
    close_the_panel(&sway, &d);
    nm.change(NmChange::DeviceState(60));
    thread::sleep(Duration::from_millis(300));
    nm.change(NmChange::AddSaved(UUID_NEW.into(), "Cafe-Libre".into()));
    assert!(wait_for_the_profile(&nm, 2), "closed: the new profile still read: {:?}", nm.calls());
    nm.change(NmChange::Connect(Some((3, UUID_NEW.into()))));
    the_wifi_rules_are_gone(&nm, &d);
    let past = (entered + Duration::from_secs(21)).saturating_duration_since(Instant::now());
    thread::sleep(past);
    assert_eq!(d.count("quick: wifi connection failed"), 0, "connected: never a failure: {:?}", d.log());
    assert!(recorded(&sway, "nmcli").iter().all(|c| !c.contains("delete")), "nothing deleted: {:?}", recorded(&sway, "nmcli"));
    assert_at_rest(&d, "ended: the timer and the follower gone");
}

/// A laptop at 8 % at start, discharging, alerts once, for the lowest
/// threshold crossed (10 %), once the server holds the name (whichever of the reading and
/// the name comes first: an alert is never lost to the start-up order).
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn battery_low_at_start_alerts_once_for_the_lowest_threshold() {
    let system = PrivateBus::start("battery-alert-system");
    let _workstation = Workstation::serve_with_display(&system, 8.0, 2);
    let bus = PrivateBus::start("battery-alert-session");
    let (sway, _hypr) = compositor("battery-alert", 1);
    let toml = "modules = [\"battery\", \"notifications\", \"clock\"]\n";
    let d = start_daemon_with(
        &sway,
        &DaemonOptions {
            bar_toml: Some(toml),
            system_bus: Some(&system.address),
            session_bus: Some(&bus.address),
            ..DaemonOptions::default()
        },
    );
    assert!(d.wait_for("bell: serving", DELAY), "{:?}", d.log());
    assert!(d.wait_for("battery: alert at 10 %", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_secs(1));
    assert_eq!(d.count("battery: alert"), 1, "{:?}", d.log());
}

/// The panel's do-not-disturb detail, Enter on its default choice, sets a
/// 30-minute do-not-disturb through the one path (the log lines and the state file say so).
#[test]
#[ignore = "headless sway, grim, dbus-daemon and wtype (nix develop)"]
fn quick_the_dnd_detail_sets_a_timed_do_not_disturb() {
    let (_bus, sway, _hypr, d) =
        quick_daemon_on("quick-dnd-timed", "modules = [\"volume\", \"quick\", \"notifications\", \"clock\"]\n", "");
    assert_eq!(quick_verb(&sway, &["--quick"]), EXIT_OK);
    assert!(d.wait_for("quick shown (rows: ", DELAY), "{:?}", d.log());
    let line = d.log().into_iter().find(|l| l.contains("quick shown (rows: ")).unwrap();
    let rows = line.split("(rows: ").nth(1).unwrap().split(';').next().unwrap();
    let downs = rows.split_whitespace().position(|r| r == "dnd").expect(&line);
    assert!(wait_until(|| sway.seat_focus() == Some(0)), "open: the bar is Exclusive");
    let mut names = vec!["Down"; downs];
    names.extend(["Return", "Return"]);
    keys(&sway, &names);
    assert!(d.wait_for("quick: do not disturb for 30 min", DELAY), "{:?}", d.log());
    assert!(d.wait_for("notifications: do not disturb on (ends in 30 min)", DELAY), "{:?}", d.log());
    let text = std::fs::read_to_string(sway.runtime.join("state/alpheus/dnd")).unwrap();
    assert!(text.starts_with("until "), "{text:?}");
}

// `alpheus-launch --notes` end to end, on the Sway backend.

/// The panel alone (the VPN needs no module), `More…` a fake, no backlight device (never /sys).
fn vpn_bar(sway: &Sway) -> String {
    format!(
        "modules = [\"quick\", \"clock\"]\n[quick]\nvpn_more = [\"fake-vpn-more\"]\n[osd]\nbacklight_dir = \"{}\"\n",
        sway.runtime.join("no-backlight").display()
    )
}

/// The quick panel's VPNs: a private system bus with the fake NetworkManager (fictional: VPN-Test-01
/// OpenVPN and WG-Test WireGuard, neither active), a fake `nmcli` recording its argv, the `Fifo`
/// fake pw-dump. `wifi_daemon`'s set-up with the VPN profiles added.
fn vpn_daemon(name: &str) -> (PrivateBus, FakeNetworkManager, Sway, FakeHyprland, Daemon) {
    let bus = PrivateBus::start(name);
    let aps = vec![FakeAp::new("Maison-Test", 80, true)];
    let vpns = vec![
        FakeVpn { name: "VPN-Test-01".into(), wireguard: false, asks: false },
        FakeVpn { name: "WG-Test".into(), wireguard: true, asks: false },
    ];
    let nm = FakeNetworkManager::serve_with(&bus, aps, vec![(UUID_HOME.into(), "Maison-Test".into())], vpns);
    let sway = Sway::start(name, 1);
    let hypr = FakeHyprland::start_on_headless(&sway.runtime, SIGNATURE);
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("theme.toml"), "theme = \"catppuccin\"\nmode = \"dark\"\n").unwrap();
    fake_stdin_recorder(&sway, "nmcli");
    fake_recorder(&sway, "fake-vpn-more");
    let toml = vpn_bar(&sway);
    let options =
        DaemonOptions { bar_toml: Some(&toml), system_bus: Some(&bus.address), pw_dump: PwDump::Fifo, ..DaemonOptions::default() };
    let d = start_daemon_with(&sway, &options);
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    (bus, nm, sway, hypr, d)
}

/// No profile name of the fixture in the daemon's log.
fn no_vpn_name_logged(d: &Daemon) -> bool {
    !d.log().iter().any(|l| ["VPN-Test-01", "WG-Test"].iter().any(|s| l.contains(s)))
}

/// `--quick vpn` opens the panel on the VPN detail; Enter on the first
/// profile records `connection up uuid …`; once NetworkManager says activated, Enter records
/// `connection down uuid …`; no profile name reaches the log.
#[test]
#[ignore = "headless sway, grim, dbus-daemon and wtype (nix develop)"]
fn quick_vpn_the_verb_opens_the_detail_and_enter_brings_a_profile_up_then_down() {
    let (_bus, nm, sway, _hypr, d) = vpn_daemon("quick-vpn-verb");
    assert_eq!(quick_verb(&sway, &["--quick", "vpn"]), EXIT_OK);
    assert!(d.wait_for("quick shown", DELAY), "{:?}", d.log());
    assert!(wait_for_the_profile(&nm, 2), "{:?}", nm.calls());
    keys(&sway, &["Return"]);
    let up = format!("nmcli connection up uuid {}", vpn_uuid(1));
    assert!(wait_for_call(&sway, "nmcli", &up), "{:?} {:?}", recorded(&sway, "nmcli"), d.log());
    assert!(d.wait_for("quick: vpn up", DELAY), "{:?}", d.log());
    nm.change(NmChange::Vpn(1, Some(1)));
    thread::sleep(Duration::from_millis(300));
    nm.change(NmChange::Vpn(1, Some(2)));
    thread::sleep(Duration::from_millis(500));
    keys(&sway, &["Return"]);
    let down = format!("nmcli connection down uuid {}", vpn_uuid(1));
    assert!(wait_for_call(&sway, "nmcli", &down), "{:?} {:?}", recorded(&sway, "nmcli"), d.log());
    assert!(d.wait_for("quick: vpn down", DELAY), "{:?}", d.log());
    assert_eq!(d.count("quick: vpn connection failed"), 0, "{:?}", d.log());
    assert!(no_vpn_name_logged(&d), "never a profile name in the log: {:?}", d.log());
}

/// An activation that fails (activating, then gone) is logged once, with a fixed
/// reason, and the rest stays quiet: closed, nothing wakes.
#[test]
#[ignore = "headless sway, grim, dbus-daemon and wtype (nix develop)"]
fn quick_vpn_a_failed_activation_is_logged_and_the_rest_stays_quiet() {
    let (_bus, nm, sway, _hypr, d) = vpn_daemon("quick-vpn-fail");
    assert_eq!(quick_verb(&sway, &["--quick", "vpn"]), EXIT_OK);
    assert!(d.wait_for("quick shown", DELAY), "{:?}", d.log());
    assert!(wait_for_the_profile(&nm, 3), "{:?}", nm.calls());
    keys(&sway, &["Down", "Return"]);
    let up = format!("nmcli connection up uuid {}", vpn_uuid(2));
    assert!(wait_for_call(&sway, "nmcli", &up), "{:?} {:?}", recorded(&sway, "nmcli"), d.log());
    nm.change(NmChange::Vpn(2, Some(1)));
    thread::sleep(Duration::from_millis(300));
    nm.change(NmChange::Vpn(2, None));
    assert!(d.wait_for("quick: vpn connection failed (the activation failed)", DELAY), "{:?}", d.log());
    assert_eq!(d.count("quick: vpn connection failed"), 1, "{:?}", d.log());
    assert!(no_vpn_name_logged(&d), "{:?}", d.log());
    close_the_panel(&sway, &d);
    assert!(d.wait_for_count("keyboard released", 1, DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_secs(1)); // the close settles (wtype's keyboard going, the D-Bus thread's last word)
    assert_at_rest(&d, "closed: the failed mark's timer went with the panel");
}
