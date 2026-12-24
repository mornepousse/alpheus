//! Shield mode.

use super::*;

// ---- Shield mode ----

impl Default for ShieldSetup<'_> {
    fn default() -> Self {
        ShieldSetup {
            on_arg: "on",
            devices: 2,
            flag_present: false,
            configured: true,
            serving: false,
            extra: "",
            notifications: true,
            list_secs: 0,
            degraded: false,
        }
    }
}

impl ShieldWorld {
    fn record(&self) -> Vec<String> {
        shield_record(&self.record)
    }

    /// Opens the panel by the verb (its first row selected) and checks that row is the Shield's: what
    /// the keys that follow act on.
    fn open_panel(&self) {
        assert_eq!(quick_verb(&self.sway, &["--quick"]), EXIT_OK);
        assert!(self.d.wait_for_count("quick shown", 1, DELAY), "{:?}", self.d.log());
        let line = self.d.log().into_iter().rev().find(|l| l.contains("quick shown")).unwrap();
        assert!(line.contains("quick shown (rows: shield"), "the Shield row is first: {line}");
    }
}

/// `alpheus-launch --shield <word>` with nothing on stdin: its exit code and what it printed.
fn shield_verb(sway: &Sway, word: &str) -> (i32, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let args: Vec<OsString> = ["--shield", word].iter().map(OsString::from).collect();
    let code = run(&args, &socket_path(&sway.runtime), &mut std::io::empty(), &mut out, &mut err);
    (code, String::from_utf8_lossy(&out).into_owned() + &String::from_utf8_lossy(&err))
}

/// Space on the Shield row runs `on`; the flag appears, the change is seen at once and announced as
/// any change, and the bar draws the glyph in the green, only while it is on.
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn shield_space_switches_on_and_the_glyph_shows() {
    let w = shield_daemon("shield-on", &ShieldSetup::default());
    let green = privacy_green();
    assert_eq!(on_the_bar(&w.sway.screenshot("HEADLESS-1").expect("grim"), green), None, "off: no glyph: {:?}", w.d.log());
    w.open_panel();
    keys(&w.sway, &["space"]);
    assert!(w.d.wait_for("shield: on", DELAY), "{:?}", w.d.log());
    assert!(w.d.wait_for("shield: now on", DELAY), "{:?}", w.d.log());
    assert!(w.flag.exists());
    assert_eq!(w.record(), ["run on"]);
    wait_for_the_glyph(&w.sway, &w.d, green);
}

/// Whether any pixel below the bar is catppuccin dark's warn: the `failed` tag of the Shield row.
fn warn_under_the_bar(s: &Ppm) -> bool {
    let warn = rgb(preset("catppuccin").unwrap().dark.warn);
    (22..s.height).any(|y| (0..s.width).any(|x| s.at(x, y) == Some(warn)))
}

/// Seconds 2 to 35 of the minute: room for a rest window that must not meet the clock's turn.
fn early_in_the_minute() {
    while !(2..=35).contains(&alpheus_base::sys::clock::LocalTime::now().0.second) {
        thread::sleep(Duration::from_millis(200));
    }
}

/// A change made elsewhere (a terminal, the boot, another session) shows at once, with nothing run by
/// alpheus: the flag's directory is watched, never polled.
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn shield_a_change_made_elsewhere_shows_at_once() {
    let w = shield_daemon("shield-elsewhere", &ShieldSetup { flag_present: true, ..ShieldSetup::default() });
    let green = privacy_green();
    wait_for_the_glyph(&w.sway, &w.d, green);
    assert_eq!(w.d.count("shield: now"), 0, "the start is a seed: {:?}", w.d.log());
    std::fs::remove_file(&w.flag).unwrap();
    assert!(w.d.wait_for("shield: now off", Duration::from_secs(1)), "{:?}", w.d.log());
    assert!(w.sway.wait_for_screen("HEADLESS-1", |s| on_the_bar(s, green).is_none()), "the glyph went: {:?}", w.d.log());
    assert!(w.record().is_empty(), "alpheus ran nothing: {:?}", w.record());
}

/// A refused password (the command exits 126): one fixed-word line with the exit code, the flag
/// unchanged, nothing named in the log.
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn shield_a_refused_password_fails() {
    let w = shield_daemon("shield-fail", &ShieldSetup { on_arg: "fail", ..ShieldSetup::default() });
    w.open_panel();
    keys(&w.sway, &["space"]);
    assert!(w.d.wait_for("shield: switching on failed (exit 126)", DELAY), "{:?}", w.d.log());
    assert!(!w.flag.exists());
    assert_eq!(w.record(), ["run fail"]);
    assert!(w.sway.wait_for_screen("HEADLESS-1", warn_under_the_bar), "`failed` shown: {:?}", w.d.log());
}

/// The panel reopened within 4 s of a failed switch shows `failed` at once, and it clears at its
/// 4 s: the panel's timer follows the view from the open (a stale `failed` never stays).
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn shield_a_panel_reopened_within_4_s_of_a_failed_switch_shows_failed_then_clears() {
    let w = shield_daemon("shield-reopen", &ShieldSetup { on_arg: "fail", ..ShieldSetup::default() });
    w.open_panel();
    keys(&w.sway, &["space"]);
    assert!(w.d.wait_for("shield: switching on failed (exit 126)", DELAY), "{:?}", w.d.log());
    let failed_at = Instant::now();
    keys(&w.sway, &["Escape"]);
    assert!(w.d.wait_for("popup closed (escape)", DELAY), "{:?}", w.d.log());
    thread::sleep(PAST_DEBOUNCE);
    assert_eq!(quick_verb(&w.sway, &["--quick"]), EXIT_OK);
    assert!(w.d.wait_for_count("quick shown", 2, DELAY), "{:?}", w.d.log());
    assert!(failed_at.elapsed() < Duration::from_secs(4), "the reopen is within the 4 s");
    assert!(w.sway.wait_for_screen("HEADLESS-1", warn_under_the_bar), "reopened: `failed` still shown: {:?}", w.d.log());
    assert!(w.sway.wait_for_screen("HEADLESS-1", |s| !warn_under_the_bar(s)), "and cleared by itself: {:?}", w.d.log());
    assert!(failed_at.elapsed() >= Duration::from_secs(3), "not before its 4 s");
}

/// Enter on the row opens the detail: one read; Enter on a device runs `allow` with its id, then the
/// list is read again.
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn shield_the_detail_lists_and_allows() {
    let w = shield_daemon("shield-detail", &ShieldSetup { flag_present: true, ..ShieldSetup::default() });
    w.open_panel();
    keys(&w.sway, &["Return"]);
    assert!(wait_until(|| w.record() == ["list"]), "{:?}", w.record());
    thread::sleep(Duration::from_millis(500)); // the listing adopted and drawn
    keys(&w.sway, &["Down", "Return"]); // the second device: Test Stick, id 12
    assert!(wait_until(|| w.record() == ["list", "allow 12", "list"]), "{:?} {:?}", w.record(), w.d.log());
    assert!(w.d.wait_for("shield: allow", DELAY), "{:?}", w.d.log());
}

/// A listing that ends after the panel closed is dropped: nothing breaks, nothing is kept, and the
/// next open reads the devices afresh and shows `Reading…` until it ends (a late listing adopted would
/// draw the devices at once: the screen right after the reopen must differ from the one after the read).
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn a_listing_after_the_panel_closed_is_dropped() {
    let w = shield_daemon("shield-late-list", &ShieldSetup { flag_present: true, list_secs: 1, ..ShieldSetup::default() });
    w.open_panel();
    keys(&w.sway, &["Return"]);
    assert!(wait_until(|| w.record() == ["list"]), "{:?}", w.record());
    thread::sleep(Duration::from_millis(200)); // `Reading…` drawn
    let first_reading = w.sway.screenshot("HEADLESS-1").map(|s| fingerprint(&s)).expect("grim reads the output");
    thread::sleep(PAST_DEBOUNCE); // past the open's own debounce: the verb really closes
    assert_eq!(quick_verb(&w.sway, &["--quick"]), EXIT_OK);
    assert!(w.d.wait_for("popup closed (verb)", DELAY), "{:?}", w.d.log());
    thread::sleep(Duration::from_millis(1800)); // the read ends and is mailed to a closed panel
    assert!(w.d.log().iter().all(|l| !l.contains("panic") && !l.contains("error in")), "{:?}", w.d.log());
    assert_eq!(w.d.count("shield: listing failed"), 0, "{:?}", w.d.log());
    thread::sleep(PAST_DEBOUNCE);
    w.open_panel();
    keys(&w.sway, &["Return"]);
    assert!(wait_until(|| w.record() == ["list", "list"]), "a fresh read, the late one was not kept: {:?}", w.record());
    thread::sleep(Duration::from_millis(200));
    let reading = w.sway.screenshot("HEADLESS-1").map(|s| fingerprint(&s)).expect("grim reads the output");
    assert_eq!(reading, first_reading, "the reopen shows `Reading…` again, as the first open did: the late listing was not adopted");
    thread::sleep(Duration::from_millis(1800)); // the second read ends and is drawn
    let listed = w.sway.screenshot("HEADLESS-1").map(|s| fingerprint(&s)).expect("grim reads the output");
    assert_ne!(reading, listed, "and the devices once read");
}

/// `--shield status` prints the state and the blocked devices; `--shield allow` opens the picker in the
/// launcher's box, a chosen line runs `allow` for that device and the client exits 0; typed text and
/// Escape run nothing (exit 1); a `--dmenu` while the picker is open is busy.
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn shield_status_and_allow_verbs() {
    let w = shield_daemon("shield-verbs", &ShieldSetup { flag_present: true, ..ShieldSetup::default() });
    let (code, out) = shield_verb(&w.sway, "status");
    assert_eq!(code, EXIT_OK, "{out}");
    assert!(
        out.starts_with("Shield: on\n") && out.contains("abcd:0001  ·  Test Keyboard") && out.contains("1234:5678  ·  Test Stick"),
        "{out}"
    );
    assert!(!out.contains("hash") && !out.contains("serial") && !out.contains("block"), "the attributes stay inside: {out}");
    // The picker: the second line chosen.
    let sway_runtime = w.sway.runtime.clone();
    let asked = thread::spawn(move || {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let args: Vec<OsString> = ["--shield", "allow"].iter().map(OsString::from).collect();
        run(&args, &socket_path(&sway_runtime), &mut std::io::empty(), &mut out, &mut err)
    });
    assert!(w.d.wait_for("launcher shown", DELAY), "{:?}", w.d.log());
    let busy = launcher(&w.sway, &Request::Dmenu { prompt: None, lines: vec!["x".into()], flags: DmenuFlags::default() });
    assert_eq!(busy, Reply::Busy, "a second script menu is refused");
    keys(&w.sway, &["Down", "Return"]);
    assert_eq!(asked.join().unwrap(), EXIT_OK);
    assert!(wait_until(|| w.record().last().is_some_and(|l| l == "allow 12")), "{:?}", w.record());
    // Escape: exit 1, nothing run.
    let before = w.record().len();
    let sway_runtime = w.sway.runtime.clone();
    let asked = thread::spawn(move || {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let args: Vec<OsString> = ["--shield", "allow"].iter().map(OsString::from).collect();
        run(&args, &socket_path(&sway_runtime), &mut std::io::empty(), &mut out, &mut err)
    });
    assert!(w.d.wait_for_count("launcher shown", 2, DELAY), "{:?}", w.d.log());
    keys(&w.sway, &["Escape"]);
    assert_eq!(asked.join().unwrap(), EXIT_CANCELLED);
    // Typed text that matches no line: nothing is allowed either.
    let sway_runtime = w.sway.runtime.clone();
    let asked = thread::spawn(move || {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let args: Vec<OsString> = ["--shield", "allow"].iter().map(OsString::from).collect();
        run(&args, &socket_path(&sway_runtime), &mut std::io::empty(), &mut out, &mut err)
    });
    assert!(w.d.wait_for_count("launcher shown", 3, DELAY), "{:?}", w.d.log());
    assert!(wtype(&w.sway, &["-s", "300", "zzzz", "-k", "Return"]).success());
    assert_eq!(asked.join().unwrap(), EXIT_CANCELLED, "typed text runs nothing");
    assert!(w.record().iter().filter(|l| l.starts_with("allow")).count() == 1, "{:?}", w.record());
    assert!(w.record().len() > before, "the two reads happened: {:?}", w.record());
}

/// The control center's verbs over the socket: `shield devices` lists the blocked devices with
/// their ids, `shield allow <id>` runs `allow` for an id of that listing and refuses any other.
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn shield_devices_round_trip() {
    use alpheus_common::wire::shield::{ShieldBody, decode};
    let w = shield_daemon("shield-devices", &ShieldSetup { flag_present: true, ..ShieldSetup::default() });
    let Reply::ShieldDevices(body) = launcher(&w.sway, &Request::ShieldDevices) else { panic!("a devices body") };
    let ShieldBody::Listed(devices) = decode(&body).unwrap() else { panic!("listed: {body}") };
    let seen: Vec<_> = devices.iter().map(|d| (d.id, d.vid_pid.as_str(), d.name.as_str())).collect();
    assert_eq!(seen, [(7, "abcd:0001", "Test Keyboard"), (12, "1234:5678", "Test Stick")]);
    // An id outside the listing: refused, nothing run.
    assert_eq!(launcher(&w.sway, &Request::ShieldAllowId(99)), Reply::Error("no such blocked device".into()));
    assert!(w.record().iter().all(|l| !l.starts_with("allow")), "{:?}", w.record());
    assert!(w.d.wait_for("shield: not started (no such blocked device)", DELAY), "{:?}", w.d.log());
    // An id of the listing runs the allow.
    assert_eq!(launcher(&w.sway, &Request::ShieldAllowId(12)), Reply::Done);
    assert!(wait_until(|| w.record().last().is_some_and(|l| l == "allow 12")), "{:?}", w.record());
}

/// The picker stayed open while the mode went off: the chosen device is not
/// allowed, the client hears why (exit 2) and nothing runs.
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn shield_a_picker_chosen_after_the_mode_went_off_allows_nothing() {
    let w = shield_daemon("shield-picker-off", &ShieldSetup { flag_present: true, ..ShieldSetup::default() });
    let sway_runtime = w.sway.runtime.clone();
    let asked = thread::spawn(move || {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let args: Vec<OsString> = ["--shield", "allow"].iter().map(OsString::from).collect();
        let code = run(&args, &socket_path(&sway_runtime), &mut std::io::empty(), &mut out, &mut err);
        (code, String::from_utf8_lossy(&err).into_owned())
    });
    assert!(w.d.wait_for("launcher shown", DELAY), "{:?}", w.d.log());
    std::fs::remove_file(&w.flag).unwrap();
    assert!(w.d.wait_for("shield: now off", DELAY), "{:?}", w.d.log());
    keys(&w.sway, &["Down", "Return"]);
    let (code, err) = asked.join().unwrap();
    assert_eq!(code, EXIT_ERROR, "{err}");
    assert!(err.contains("the shield is off"), "{err}");
    assert!(w.d.wait_for("shield: not started (the shield is off)", DELAY), "{:?}", w.d.log());
    assert!(w.record().iter().all(|l| !l.starts_with("allow")), "nothing allowed: {:?}", w.record());
}

/// Without `[shield]` nothing exists: no log line, no row, no glyph, every word exit 2.
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn shield_unconfigured_is_silent() {
    let w = shield_daemon("shield-none", &ShieldSetup { configured: false, ..ShieldSetup::default() });
    for word in ["on", "off", "toggle", "status", "allow"] {
        let (code, out) = shield_verb(&w.sway, word);
        assert_eq!(code, EXIT_ERROR, "{word}: {out}");
        assert!(out.contains("shield is not configured in bar.toml"), "{word}: {out}");
    }
    assert_eq!(quick_verb(&w.sway, &["--quick"]), EXIT_OK);
    assert!(w.d.wait_for("quick shown", DELAY), "{:?}", w.d.log());
    assert!(w.d.log().iter().all(|l| !l.contains("shield:")), "{:?}", w.d.log());
    // The Shield row would be the first of the line's rows (`rows: shield …`): none of them is.
    let shown: Vec<String> = w.d.log().into_iter().filter(|l| l.contains("quick shown")).collect();
    assert_eq!(shown.len(), 1, "{:?}", w.d.log());
    assert!(shown[0].contains("rows: "), "the rows are named, so the check below is not vacuous: {}", shown[0]);
    assert!(!shown[0].contains("shield"), "no Shield row: {}", shown[0]);
    assert!(w.record().is_empty());
}

/// A verb refused before it ran leaves one closed-list line, with the same words the client reads.
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn shield_a_refused_verb_is_logged() {
    let w = shield_daemon("shield-refused", &ShieldSetup::default());
    let (code, out) = shield_verb(&w.sway, "allow");
    assert_eq!(code, EXIT_ERROR, "{out}");
    assert!(out.contains("the shield is off"), "{out}");
    assert!(w.d.wait_for("shield: not started (the shield is off)", DELAY), "{:?}", w.d.log());
    assert!(w.record().is_empty());
}

/// The state changes of a configured daemon: with a private session bus alpheus serves the
/// notifications and gives its notice; without one it logs once that it could not.
#[test]
#[ignore = "headless sway, grim, dbus-daemon and wtype (nix develop)"]
fn shield_a_notice_is_given_only_while_serving() {
    let silent = shield_daemon("shield-notice-no", &ShieldSetup { flag_present: true, ..ShieldSetup::default() });
    std::fs::remove_file(&silent.flag).unwrap();
    assert!(silent.d.wait_for("shield: no notification (not serving)", DELAY), "{:?}", silent.d.log());
    drop(silent);
    let serving = shield_daemon("shield-notice-yes", &ShieldSetup { flag_present: true, serving: true, ..ShieldSetup::default() });
    std::fs::remove_file(&serving.flag).unwrap();
    assert!(serving.d.wait_for("shield: now off", DELAY), "{:?}", serving.d.log());
    thread::sleep(Duration::from_millis(500));
    assert_eq!(serving.d.count("no notification"), 0, "{:?}", serving.d.log());
}

/// No watch (the flag's directory is a link to the config directory, one inotify descriptor for both):
/// the flag is read again at each panel open, never on a timer.
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn the_degraded_mode_rereads_at_open() {
    let w = shield_daemon("shield-degraded-open", &ShieldSetup { degraded: true, ..ShieldSetup::default() });
    assert!(w.d.wait_for("shield: flag not watched (shares the config directory's watch)", DELAY), "{:?}", w.d.log());
    std::fs::write(&w.flag, "").unwrap();
    thread::sleep(Duration::from_secs(1));
    assert_eq!(w.d.count("shield: now on"), 0, "nobody told it: {:?}", w.d.log());
    assert_eq!(quick_verb(&w.sway, &["--quick"]), EXIT_OK);
    assert!(w.d.wait_for("shield: now on", DELAY), "the open read it: {:?}", w.d.log());
}

/// Degraded, a command that exits 0 and a flag that appears later, unwatched: at the grace's end the
/// flag is read before the attempt is judged, so it ends as a success, never "no change after the
/// command".
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn the_degraded_mode_reads_the_flag_before_judging_the_grace() {
    let w = shield_daemon("shield-degraded-tick", &ShieldSetup { degraded: true, on_arg: "noop", ..ShieldSetup::default() });
    assert!(w.d.wait_for("shield: flag not watched (shares the config directory's watch)", DELAY), "{:?}", w.d.log());
    w.open_panel();
    keys(&w.sway, &["space"]);
    assert!(w.d.wait_for("shield: on", DELAY), "{:?}", w.d.log());
    thread::sleep(Duration::from_millis(800)); // the command exited 0 and the flag is not there
    std::fs::write(&w.flag, "").unwrap();
    assert!(w.d.wait_for("shield: now on", Duration::from_secs(8)), "read at the grace's end: {:?}", w.d.log());
    thread::sleep(Duration::from_secs(1));
    assert_eq!(w.d.count("switching on failed"), 0, "{:?}", w.d.log());
}

/// 0 loop wake-ups at rest, configured, on and off: after a switch, a listing and a close, none of the
/// shield's timers is left armed.
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn shield_at_rest_no_wakeups() {
    let w = shield_daemon("shield-rest", &ShieldSetup { notifications: false, on_arg: "slow", ..ShieldSetup::default() });
    early_in_the_minute();
    w.open_panel();
    keys(&w.sway, &["space"]);
    assert!(w.d.wait_for("shield: now on", DELAY), "{:?}", w.d.log());
    // Past the key's repeat timer (SCTK's, once ~0.6 s after a press).
    thread::sleep(Duration::from_millis(1300));
    let (before, ticks) = (w.d.main_thread_wakeups(), w.d.main_thread_cpu_ticks());
    thread::sleep(Duration::from_secs(5));
    assert_eq!(w.d.main_thread_wakeups().saturating_sub(before), 0, "on, panel open: nothing armed: {:?}", w.d.log());
    assert_no_spin(w.d.main_thread_cpu_ticks().saturating_sub(ticks), Duration::from_secs(5), "the loop thread");
    keys(&w.sway, &["Return"]);
    assert!(wait_until(|| w.record().contains(&"list".to_string())), "{:?}", w.record());
    thread::sleep(Duration::from_millis(400));
    // Closed by a click (a key's close leaves SCTK's repeat timer to fire once).
    w.sway.click(640, 10, "button1");
    assert!(w.d.wait_for("popup closed (outside click)", DELAY), "{:?}", w.d.log());
    early_in_the_minute();
    thread::sleep(Duration::from_millis(500));
    let (before, ticks) = (w.d.main_thread_wakeups(), w.d.main_thread_cpu_ticks());
    thread::sleep(Duration::from_secs(5));
    assert_eq!(w.d.main_thread_wakeups().saturating_sub(before), 0, "closed: {:?}", w.d.log());
    assert_no_spin(w.d.main_thread_cpu_ticks().saturating_sub(ticks), Duration::from_secs(5), "the loop thread");
}

/// The `shield` hook: a change inside the quiet window fires nothing; one past it runs the hook once
/// with `ALPHEUS_SHIELD` (the flag's change, whoever made it); the log names the event only.
#[test]
#[ignore = "headless sway (nix develop)"]
fn shield_the_hook_fires_on_a_change_past_the_quiet_window() {
    let w = shield_daemon(
        "shield-hook",
        &ShieldSetup {
            flag_present: true,
            notifications: false,
            extra: "[hooks]\nshield = [\"hook-rec\", \"up\"]\n",
            ..ShieldSetup::default()
        },
    );
    assert!(w.d.wait_for("hooks: 1 set", DELAY), "{:?}", w.d.log());
    std::fs::remove_file(&w.flag).unwrap();
    assert!(w.d.wait_for("shield: now off", DELAY), "{:?}", w.d.log());
    past_the_quiet_window();
    if w.d.count("hooks: quiet window over") > 0 {
        eprintln!("inconclusive: the first change came after the quiet window: {:?}", w.d.log());
        return;
    }
    assert!(recorded(&w.sway, "hook-rec").is_empty(), "nothing fired inside the quiet window: {:?}", w.d.log());
    std::fs::write(&w.flag, "").unwrap();
    assert!(w.d.wait_for("hook: shield", DELAY), "{:?}", w.d.log());
    assert_eq!(recorded(&w.sway, "hook-rec"), ["hook-rec up|ALPHEUS_EVENT=shield ALPHEUS_SHIELD=on "]);
}
