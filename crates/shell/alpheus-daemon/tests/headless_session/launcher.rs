//! The launcher box end to end: toggle, calculator, a question, the dmenu clients, the socket.

use super::*;

#[test]
#[ignore = "headless sway (nix develop)"]
fn toggle_opens_and_closes_the_launcher() {
    let (sway, _hypr, mut d) = boot("launcher-toggle", 1, &DaemonOptions::default());
    ready(&d);
    let mode = std::fs::metadata(socket_path(&sway.runtime)).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600, "owner-only socket");
    assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
    assert!(d.wait_for(SHOWN, DELAY), "{:?}", d.log());
    // Past TOGGLE_DEBOUNCE: a real Toggle closes it.
    thread::sleep(Duration::from_millis(300));
    assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
    assert!(d.wait_for("launcher closed (toggle)", DELAY), "{:?}", d.log());
    // close is idempotent: answered, nothing to close.
    assert_eq!(launcher(&sway, &Request::Close), Reply::Done);
    assert_eq!(launcher(&sway, &Request::Close), Reply::Done);
    // Mod+Space twice quickly (the Hyprland press-bind refire,
    // 2026-10-06): the box opens, and the second Toggle — arriving within
    // TOGGLE_DEBOUNCE — is still answered Done (alpheus-launch exits 0) but
    // must NOT close the box back down. This replaces the previous
    // expectation here (opened then closed, "never two boxes"): that was
    // exactly the bug a real Hyprland press bind triggers on release.
    // Both sent back to back, without waiting for "shown": the second is
    // then within the window whatever the machine load (the unit test of
    // `toggle_is_debounced` is the precise check of the 250 ms edge).
    assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
    assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
    assert!(d.wait_for_count(SHOWN, 2, DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_millis(300));
    assert_eq!(d.count("launcher closed (toggle)"), 1, "the quick second Toggle must not close it: {:?}", d.log());
    // Past the window, a Toggle closes it for good.
    assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
    assert!(d.wait_for_count("launcher closed (toggle)", 2, DELAY), "{:?}", d.log());
    assert_eq!(d.count("launcher closed ("), 2, "the two Close requests closed nothing: {:?}", d.log());
    assert_eq!(d.exit(Duration::from_millis(100)), None, "the bar keeps running");
}

/// `--calc`: the calculator opens with no scan, Enter copies the result through
/// `copy` (a stub script, never `wl-copy`), and a second `--calc` past the debounce closes it.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn calc_opens_the_calculator_and_enter_copies() {
    use std::os::unix::fs::PermissionsExt;
    let (sway, _hypr) = compositor("launcher-calc", 1);
    let copied = sway.runtime.join("copied");
    let stub = sway.runtime.join("fake-copy");
    std::fs::write(&stub, format!("#!/bin/sh\ncat > '{0}.tmp' && mv '{0}.tmp' '{0}'\n", copied.display())).unwrap();
    std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).unwrap();
    let toml = format!("copy = [\"{}\"]\n", stub.display());
    let mut d = start_daemon_with(&sway, &DaemonOptions { launcher_toml: Some(&toml), ..DaemonOptions::default() });
    ready(&d);
    assert_eq!(script(&sway, &["--calc"], "").join().unwrap(), (0, String::new(), String::new()));
    assert!(d.wait_for(SHOWN, DELAY), "{:?}", d.log());
    assert_eq!(d.count(SCAN_STARTED), 0, "the calculator scans nothing: {:?}", d.log());
    // One wtype process: its virtual keyboard is the seat's only one (see `wtype_spawn`).
    assert!(wtype(&sway, &["-s", "300", "6*7", "-k", "Return"]).success());
    wait_for_file(&copied, DELAY);
    assert_eq!(std::fs::read_to_string(&copied).unwrap(), "42", "the result alone on the copy program's stdin");
    assert!(d.wait_for("launcher closed (activated)", DELAY), "{:?}", d.log());
    // Past TOGGLE_DEBOUNCE, a second `--calc` closes an open calculator.
    assert_eq!(script(&sway, &["--calc"], "").join().unwrap().0, 0);
    assert!(d.wait_for_count(SHOWN, 2, DELAY), "{:?}", d.log());
    thread::sleep(PAST_DEBOUNCE);
    assert_eq!(script(&sway, &["--calc"], "").join().unwrap().0, 0);
    assert!(d.wait_for("launcher closed (toggle)", DELAY), "{:?}", d.log());
    assert_eq!(d.count(SCAN_STARTED), 0, "neither calculator open scanned: {:?}", d.log());
    // The control: an apps open logs that line, so the zeros above can go red.
    assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
    assert!(d.wait_for_count(SHOWN, 3, DELAY), "{:?}", d.log());
    assert!(d.wait_for(SCAN_STARTED, DELAY), "an apps open scans: {:?}", d.log());
    assert_eq!(d.exit(Duration::from_millis(100)), None, "the bar keeps running");
}

/// Tools menu, `--tools`: the menu opens with no scan; a second `--tools` past the debounce closes
/// it; `/` then `reload`, Enter and a second Enter to confirm, runs `[tools] reload` through a stub (never the
/// real reload script) after the box closed, never the in-place restart, and the log names the built-in by id,
/// never the command.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn tools_opens_and_a_builtin_runs_after_the_box_closed() {
    let (sway, _hypr) = compositor("tools-open", 1);
    fake_recorder(&sway, "fake-reload");
    let toml = "[tools]\nreload = [\"fake-reload\", \"--now\"]\n";
    let mut d = start_daemon_with(&sway, &DaemonOptions { launcher_toml: Some(toml), ..DaemonOptions::default() });
    ready(&d);
    assert_eq!(launcher(&sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for(SHOWN, DELAY), "{:?}", d.log());
    assert_eq!(d.count(SCAN_STARTED), 0, "the Tools menu alone scans nothing: {:?}", d.log());
    thread::sleep(PAST_DEBOUNCE);
    assert_eq!(launcher(&sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for("launcher closed (toggle)", DELAY), "{:?}", d.log());
    assert_eq!(launcher(&sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for_count(SHOWN, 2, DELAY), "{:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "/reload", "-k", "Return", "-s", "800", "-k", "Return"]).success());
    assert!(wait_for_call(&sway, "fake-reload", "fake-reload --now"), "{:?} {:?}", recorded(&sway, "fake-reload"), d.log());
    assert!(d.wait_for("tools: built-in reload", DELAY), "{:?}", d.log());
    assert!(d.wait_for("launcher closed (activated)", DELAY), "{:?}", d.log());
    assert!(!d.log().iter().any(|l| l.contains("fake-reload") || l.contains("--now")), "never the command: {:?}", d.log());
    assert!(!d.log().iter().any(|l| l.contains("settings: restarting")), "a set command, never the restart: {:?}", d.log());
    assert_eq!(d.exit(Duration::from_millis(100)), None, "the bar keeps running");
}

/// The letters of the Tools root: `y`, a user entry's own `key`, runs its command once (a recorder
/// on the private `PATH`); `n`, Notes' letter (Notes pinned at the root, where its capsule shows),
/// replays its verb once, the pad shown after the box closed.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn tools_a_letter_runs_its_builtin_after_the_box_closed() {
    let (sway, _hypr) = compositor("tools-letter", 1);
    let rec = fake_recorder(&sway, "fake-mine");
    let toml =
        format!("[tools]\nroot = [\"notes\"]\n[[tools.entry]]\nname = \"Mine\"\nrun = [\"{}\", \"--go\"]\nkey = \"y\"\n", rec.display());
    let d = start_daemon_with(&sway, &DaemonOptions { launcher_toml: Some(&toml), ..DaemonOptions::default() });
    ready(&d);
    tools_open_and_type(&sway, &d, 1, &["y"]);
    assert!(wait_for_call(&sway, "fake-mine", "fake-mine --go"), "{:?} {:?}", recorded(&sway, "fake-mine"), d.log());
    assert!(d.wait_for("launcher closed (activated)", DELAY), "{:?}", d.log());
    tools_open_and_type(&sway, &d, 2, &["n"]);
    assert!(d.wait_for("tools: built-in notes", DELAY), "{:?}", d.log());
    assert!(d.wait_for(NOTES_SHOWN, DELAY), "the letter replays the pad's verb: {:?}", d.log());
    thread::sleep(Duration::from_millis(600));
    let log = d.log();
    let at = |what: &str, nth: usize| log.iter().enumerate().filter(|(_, l)| l.contains(what)).nth(nth).map(|(i, _)| i);
    let (closed, shown) = (at("launcher closed (activated)", 1), at(NOTES_SHOWN, 0));
    assert!(closed.is_some() && shown.is_some() && closed < shown, "the pad opened before the box closed: {log:?}");
    assert_eq!(recorded(&sway, "fake-mine").len(), 1, "one letter, one run: {log:?}");
    assert_eq!(d.count("tools: built-in notes"), 1, "one letter, one verb: {log:?}");
    assert_eq!(d.count(NOTES_SHOWN), 1, "{log:?}");
    assert!(log.iter().all(|l| !l.contains("fake-mine") && !l.contains("--go")), "never the command: {log:?}");
}

/// `/` or Space at the Tools root starts the search: the letters after it are text, nothing runs and
/// the box stays open; Enter then runs the search's hit. A root user entry claims `n` before Notes
/// (the root's entries claim first) and the loss is one count in the log; plain `n`, the control,
/// runs it.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn tools_panel_slash_then_letters_search() {
    let (sway, _hypr) = compositor("tools-slash-letters", 1);
    let rec = fake_recorder(&sway, "fake-mine");
    let toml = format!("[[tools.entry]]\nname = \"Mine\"\nrun = [\"{}\"]\nkey = \"n\"\n", rec.display());
    let d = start_daemon_with(&sway, &DaemonOptions { launcher_toml: Some(&toml), ..DaemonOptions::default() });
    ready(&d);
    // The control: `n` alone is live, and runs the entry that claimed it first.
    tools_open_and_type(&sway, &d, 1, &["n"]);
    assert!(wait_until(|| recorded(&sway, "fake-mine").len() == 1), "{:?}", d.log());
    assert!(d.wait_for("tools: 1 letters taken twice", DELAY), "Notes lost its letter, counted: {:?}", d.log());
    assert!(d.wait_for("launcher closed (activated)", DELAY), "{:?}", d.log());
    // `/` then `notes`: a search, held open by the typist; Enter 1.5 s later runs its hit.
    assert_eq!(launcher(&sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for_count(SHOWN, 2, DELAY), "{:?}", d.log());
    let typing = wtype_spawn(&sway, &["-s", "300", "/notes", "-s", "1500", "-k", "Return"]);
    thread::sleep(Duration::from_millis(1000));
    assert_eq!(recorded(&sway, "fake-mine").len(), 1, "a letter after `/` ran its tool: {:?}", d.log());
    assert_eq!(d.count("tools: built-in"), 0, "{:?}", d.log());
    assert_eq!(d.count("launcher closed ("), 1, "the box stays open while searching: {:?}", d.log());
    assert!(typing.wait().unwrap().success());
    assert!(d.wait_for("tools: built-in notes", DELAY), "the search found Notes: {:?}", d.log());
    assert!(d.wait_for_count("launcher closed (activated)", 2, DELAY), "{:?}", d.log());
    assert!(d.wait_for(NOTES_SHOWN, DELAY), "{:?}", d.log());
    thread::sleep(PAST_DEBOUNCE);
    // Space then `n`: text too; Escape closes.
    assert_eq!(launcher(&sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for_count(SHOWN, 3, DELAY), "{:?}", d.log());
    let typing = wtype_spawn(&sway, &["-s", "300", "-k", "space", "n", "-s", "1500", "-k", "Escape"]);
    thread::sleep(Duration::from_millis(1000));
    assert_eq!(d.count("launcher closed ("), 2, "the box stays open while searching: {:?}", d.log());
    assert!(typing.wait().unwrap().success());
    assert!(d.wait_for("launcher closed (escape)", DELAY), "{:?}", d.log());
    assert_eq!(recorded(&sway, "fake-mine").len(), 1, "a letter after Space ran its tool: {:?}", d.log());
    assert_eq!(d.count("tools: built-in"), 1, "{:?}", d.log());
}

/// Tab changes the panel's tab: Enter on All's first tool runs Alpha's entry (the control); Tab
/// twice opens Beta's tab and Enter runs its first tool; Shift+Tab from All wraps to the last tab.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn tools_panel_tab_changes_the_tab() {
    let (sway, _hypr) = compositor("tools-panel-tab", 1);
    let a = fake_recorder(&sway, "fake-alpha");
    let b = fake_recorder(&sway, "fake-beta");
    let toml = format!(
        "[tools]\nbuiltins = false\n[[tools.category]]\nname = \"Alpha\"\n[[tools.category]]\nname = \"Beta\"\n\
         [[tools.entry]]\nname = \"First\"\ncategory = \"Alpha\"\nrun = [\"{}\"]\n\
         [[tools.entry]]\nname = \"Second\"\ncategory = \"Beta\"\nrun = [\"{}\"]\n",
        a.display(),
        b.display()
    );
    let d = start_daemon_with(&sway, &DaemonOptions { launcher_toml: Some(&toml), ..DaemonOptions::default() });
    ready(&d);
    tools_open_and_type(&sway, &d, 1, &["-k", "Return"]);
    assert!(wait_until(|| recorded(&sway, "fake-alpha").len() == 1), "All's first tool: {:?}", d.log());
    assert!(d.wait_for_count("launcher closed (activated)", 1, DELAY), "{:?}", d.log());
    tools_open_and_type(&sway, &d, 2, &["-k", "Tab", "-k", "Tab", "-k", "Return"]);
    assert!(wait_until(|| recorded(&sway, "fake-beta").len() == 1), "Beta's tab: {:?}", d.log());
    assert!(d.wait_for_count("launcher closed (activated)", 2, DELAY), "{:?}", d.log());
    tools_open_and_type(&sway, &d, 3, &["-M", "shift", "-k", "Tab", "-m", "shift", "-k", "Return"]);
    assert!(wait_until(|| recorded(&sway, "fake-beta").len() == 2), "Shift+Tab wraps to Beta: {:?}", d.log());
    assert!(d.wait_for_count("launcher closed (activated)", 3, DELAY), "{:?}", d.log());
    assert_eq!(recorded(&sway, "fake-alpha").len(), 1, "a tab change runs nothing: {:?}", d.log());
}

/// Nothing at rest after a cycle of moves: opened with every shown built-in, moved through the
/// panel's rows (→ and ← on a tool without choices do nothing), closed by Escape; no loop wake-up in 5 s, the thread count where it was.
/// Then the same with `[wallpaper]` set (its entry shown in Utilities, the folder never read by a move):
/// still no loop wake-up and no thread left.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn tools_panel_at_rest_no_wakeups_after_a_cycle_with_and_without_a_wallpaper() {
    tools_panel_rest("tools-panel-rest", false);
    tools_panel_rest("tools-panel-rest-wall", true);
}

fn tools_panel_rest(name: &str, wallpaper: bool) {
    let (sway, _hypr) = compositor(name, 1);
    let toml = wallpaper.then(|| wallpaper_setup(&sway, ""));
    let d =
        start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(CLOCK_BAR), launcher_toml: toml.as_deref(), ..DaemonOptions::default() });
    ready(&d);
    thread::sleep(Duration::from_millis(500));
    let threads = d.threads();
    tools_open_and_type(&sway, &d, 1, &["-k", "Down", "-k", "Right", "-k", "Down", "-k", "Left", "-k", "Up", "-k", "Escape"]);
    assert!(d.wait_for("launcher closed (escape)", DELAY), "{:?}", d.log());
    assert_eq!(d.count("tools: built-in"), 0, "a move runs nothing: {:?}", d.log());
    thread::sleep(Duration::from_millis(1500));
    away_from_the_minute();
    assert_at_rest(&d, "at rest after a cycle of moves");
    assert_eq!(d.threads(), threads, "no thread left behind");
    assert_eq!(d.count("wallpaper: applied"), 0, "a move applies nothing: {:?}", d.log());
}

/// Launcher 2, `?`: Enter opens the percent-encoded search URL through `open` (a stub script,
/// never `xdg-open`), and the text typed is logged nowhere.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn a_question_mark_opens_the_search_url() {
    use std::os::unix::fs::PermissionsExt;
    let (sway, _hypr) = compositor("launcher-search", 1);
    let opened = sway.runtime.join("opened");
    let stub = sway.runtime.join("fake-open");
    std::fs::write(&stub, format!("#!/bin/sh\nprintf '%s\\n' \"$@\" > '{0}.tmp' && mv '{0}.tmp' '{0}'\n", opened.display())).unwrap();
    std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).unwrap();
    let toml = format!("open = [\"{}\"]\n", stub.display());
    let d = start_daemon_with(&sway, &DaemonOptions { launcher_toml: Some(&toml), ..DaemonOptions::default() });
    ready(&d);
    assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
    assert!(d.wait_for(SHOWN, DELAY), "{:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "? rust ratatui", "-k", "Return"]).success());
    wait_for_file(&opened, DELAY);
    assert_eq!(std::fs::read_to_string(&opened).unwrap(), "https://duckduckgo.com/?q=rust%20ratatui\n");
    assert!(d.wait_for("launcher closed (activated)", DELAY), "{:?}", d.log());
    assert!(d.log().iter().all(|l| !l.contains("ratatui")), "the typed text is never logged: {:?}", d.log());
}

#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn typing_launches_the_fake_program() {
    let (sway, _hypr) = compositor("launcher-type", 1);
    fake_program(&sway, "fake-notes");
    let entry = desktop("Fakenotes", "fake-notes --new-window %U");
    let files = [("alpheus-fake-notes.desktop", entry.as_str())];
    let d = start_daemon_with(&sway, &DaemonOptions { desktop_files: &files, ..DaemonOptions::default() });
    ready(&d);
    assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
    assert!(d.wait_for(SHOWN, DELAY), "{:?}", d.log());
    // -s 300: wtype's virtual keyboard appears first; the open launcher
    // binds it (capability appearing while open) before the keys arrive.
    assert!(wtype(&sway, &["-s", "300", "fakeno", "-k", "Return"]).success());
    let marker = sway.runtime.join("launched-fake-notes");
    wait_for_file(&marker, DELAY);
    assert_eq!(std::fs::read_to_string(&marker).unwrap(), "--new-window\n", "argv, %U removed, no shell");
    assert!(d.wait_for("launcher closed (activated)", DELAY), "{:?}", d.log());
    let history = std::fs::read_to_string(sway.runtime.join("state/alpheus/launcher-history")).unwrap();
    assert!(history.lines().any(|l| l.ends_with("\tapp:alpheus-fake-notes.desktop")), "{history:?}");
    assert!(!history.contains("fakeno"), "never typed text in the history: {history:?}");
}

#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn dmenu_round_trip_and_cancel() {
    let (sway, _hypr, d) = boot("launcher-dmenu", 1, &DaemonOptions::default());
    ready(&d);
    // A choice: the line on stdout, exit 0.
    let menu = script(&sway, &["--dmenu", "--prompt", "Pick"], "alpha\nbeta\ngamma\n");
    assert!(d.wait_for_count(SHOWN, 1, DELAY), "{:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "gam", "-k", "Return"]).success());
    let (code, out, _) = menu.join().unwrap();
    assert_eq!((code, out.as_str()), (EXIT_OK, "gamma\n"));
    assert!(d.wait_for("launcher closed (activated)", DELAY), "{:?}", d.log());
    // A second script menu while one is open: refused, exit 2. Then Escape: nothing printed, exit 1.
    let menu = script(&sway, &["--dmenu"], "one\ntwo\n");
    assert!(d.wait_for_count(SHOWN, 2, DELAY), "{:?}", d.log());
    let (code, out, err) = script(&sway, &["--dmenu"], "other\n").join().unwrap();
    assert_eq!((code, out.as_str()), (EXIT_ERROR, ""));
    assert!(err.contains("another menu is already open"), "{err}");
    assert!(wtype(&sway, &["-s", "300", "-k", "Escape"]).success());
    let (code, out, _) = menu.join().unwrap();
    assert_eq!((code, out.as_str()), (EXIT_CANCELLED, ""));
    assert!(d.wait_for("launcher closed (escape)", DELAY), "{:?}", d.log());
    // Each close by a key (Return, then Escape) kept the keyboard bound, though the key was still
    // down: its focus, the launcher's box, died with it.
    assert!(d.wait_for_count("keyboard kept", 2, DELAY), "the keyboard was not kept at rest: {:?}", d.log());
    // Free text with no lines (a menu script's "Cible (IP / hôte)"): Enter returns what was typed.
    let menu = script(&sway, &["--dmenu", "--prompt", "Target"], "");
    assert!(d.wait_for_count(SHOWN, 3, DELAY), "{:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "10.0.0.1", "-k", "Return"]).success());
    let (code, out, _) = menu.join().unwrap();
    assert_eq!((code, out.as_str()), (EXIT_OK, "10.0.0.1\n"));
}

/// The output's pixels below the bar (whose clock may tick between two shots): the launcher box.
fn below_the_bar(sway: &Sway) -> Vec<[u8; 3]> {
    let s = sway.screenshot("HEADLESS-1").expect("grim reads the output");
    (100..s.height).flat_map(|y| (0..s.width).map(move |x| (x, y))).filter_map(|(x, y)| s.at(x, y)).collect()
}

/// A dmenu menu that types `text` (then waits before Enter): what the box showed once the text
/// was drawn, and what the client got.
fn typed_menu(sway: &Sway, d: &Daemon, shown: usize, args: &[&str], text: &str) -> (Vec<[u8; 3]>, (i32, String, String)) {
    let menu = script(sway, args, "");
    assert!(d.wait_for_count(SHOWN, shown, DELAY), "{:?}", d.log());
    // The box drawn (its first frame committed, then given time to reach the screen), nothing
    // typed yet: the frame to tell typing from.
    thread::sleep(Duration::from_millis(200));
    let empty = below_the_bar(sway);
    let keys = wtype_spawn(sway, &["-s", "300", text, "-s", "3000", "-k", "Return"]);
    let t = Instant::now();
    let mut last = empty.clone();
    let drawn = loop {
        assert!(t.elapsed() < DELAY, "the typed text was never drawn");
        thread::sleep(Duration::from_millis(150));
        let now = below_the_bar(sway);
        if now != empty && now == last {
            break now;
        }
        last = now;
    };
    assert!(keys.wait().unwrap().success());
    (drawn, menu.join().unwrap())
}

/// `--dmenu --password` (networkmanager_dmenu's Wi-Fi key): the typed characters come back as
/// is; the box showed dots — two passwords of one length draw the same pixels, where the same
/// text without `--password` draws others —; the daemon's log never holds the text, and the
/// launcher's history never sees it.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn dmenu_password_shows_dots_and_keeps_nothing() {
    let (sway, _hypr, d) = boot("launcher-password", 1, &DaemonOptions::default());
    ready(&d);
    let (first, got) = typed_menu(&sway, &d, 1, &["--dmenu", "--password", "-p", "Key"], "hunter2");
    assert_eq!(got, (EXIT_OK, "hunter2\n".into(), String::new()));
    let (second, got) = typed_menu(&sway, &d, 2, &["--dmenu", "--password", "-p", "Key"], "abcdefg");
    assert_eq!(got, (EXIT_OK, "abcdefg\n".into(), String::new()));
    assert!(first == second, "seven dots both times, whatever was typed");
    let (plain, got) = typed_menu(&sway, &d, 3, &["--dmenu", "-p", "Key"], "hunter2");
    assert_eq!(got.1, "hunter2\n");
    assert!(plain != first, "without --password the text itself is drawn");
    assert!(d.wait_for_count("launcher closed (activated)", 3, DELAY), "{:?}", d.log());
    let log = d.log();
    assert!(!log.iter().any(|l| l.contains("abcdefg") || l.contains("hunter2")), "typed text in the daemon's log: {log:?}");
    let history = std::fs::read_to_string(sway.runtime.join("state/alpheus/launcher-history")).unwrap_or_default();
    assert!(!history.contains("hunter2") && !history.contains("abcdefg"), "{history:?}");
}

/// `--dmenu --index` (audio-switcher, bzmenu): the third line prints 2; typed text that matches
/// no line prints -1, as fuzzel does, and exits 0.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn dmenu_index_prints_the_position() {
    let (sway, _hypr, d) = boot("launcher-index", 1, &DaemonOptions::default());
    ready(&d);
    let menu = script(&sway, &["--dmenu", "--index"], "alpha\nbeta\ngamma\ndelta\n");
    assert!(d.wait_for_count(SHOWN, 1, DELAY), "{:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "-k", "Down", "-k", "Down", "-k", "Return"]).success());
    assert_eq!(menu.join().unwrap(), (EXIT_OK, "2\n".into(), String::new()));
    let menu = script(&sway, &["--dmenu", "--index"], "alpha\nbeta\n");
    assert!(d.wait_for_count(SHOWN, 2, DELAY), "{:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "zzz", "-k", "Return"]).success());
    assert_eq!(menu.join().unwrap(), (EXIT_OK, "-1\n".into(), String::new()));
}

/// `--dmenu --visible 2` (a menu script's home menu): the two categories on an empty
/// query, any line by typing; with `--index`, its position among all the lines.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn dmenu_visible_lists_the_first_lines_and_searches_them_all() {
    let (sway, _hypr, d) = boot("launcher-visible", 1, &DaemonOptions::default());
    ready(&d);
    let input = "Captures\nAffichage\nCaptures · Zone\nAffichage · Luminosité · 50%\n";
    let menu = script(&sway, &["--dmenu", "--visible", "2"], input);
    assert!(d.wait_for_count(SHOWN, 1, DELAY), "{:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "-k", "Down", "-k", "Down", "-k", "Down", "-k", "Return"]).success());
    assert_eq!(menu.join().unwrap(), (EXIT_OK, "Affichage\n".into(), String::new()), "two lines listed: Down stops on the second");
    let menu = script(&sway, &["--dmenu", "--visible", "2"], input);
    assert!(d.wait_for_count(SHOWN, 2, DELAY), "{:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "lumi", "-k", "Return"]).success());
    assert_eq!(menu.join().unwrap(), (EXIT_OK, "Affichage · Luminosité · 50%\n".into(), String::new()));
    let menu = script(&sway, &["--dmenu", "--index", "--visible", "2"], input);
    assert!(d.wait_for_count(SHOWN, 3, DELAY), "{:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "zone", "-k", "Return"]).success());
    assert_eq!(menu.join().unwrap(), (EXIT_OK, "2\n".into(), String::new()));
    // A query matching more than N lines lists them all: "a" matches the four, and 0 to 3 Downs
    // reach four different lines (cut to two, the third and fourth would repeat the second). The
    // order is nucleo's, not pinned here.
    let mut chosen = std::collections::BTreeSet::new();
    for downs in 0..4 {
        let menu = script(&sway, &["--dmenu", "--index", "--visible", "2"], input);
        assert!(d.wait_for_count(SHOWN, 4 + downs, DELAY), "{:?}", d.log());
        let mut keys = vec!["-s", "300", "a"];
        keys.extend(std::iter::repeat_n(["-k", "Down"], downs).flatten());
        keys.extend(["-k", "Return"]);
        assert!(wtype(&sway, &keys).success());
        let (code, out, err) = menu.join().unwrap();
        assert_eq!((code, err), (EXIT_OK, String::new()));
        chosen.insert(out);
    }
    assert_eq!(chosen.into_iter().collect::<Vec<_>>(), ["0\n", "1\n", "2\n", "3\n"], "every line reachable");
}

/// A dead key half typed in one launcher must not reach the next one: the keyboard is kept past
/// a close (decisions.md, "The launcher keeps its keyboard after a close"), and SCTK never resets
/// its compose state, so without a reset the next open's first `e` came out `é`. The dead key is
/// typed by a wtype that stays alive past the close (its keyboard is the seat's, so the bound
/// one is kept); the choice, not the query, is read back.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn a_dead_key_left_pending_does_not_reach_the_next_open() {
    let (sway, _hypr, mut d) = boot("launcher-dead-key", 1, &DaemonOptions::default());
    ready(&d);
    let menu = script(&sway, &["--dmenu"], "e\n\u{e9}\n");
    assert!(d.wait_for_count(SHOWN, 1, DELAY), "{:?}", d.log());
    let held = wtype_spawn(&sway, &["-s", "300", "-k", "dead_acute", "-s", "4000"]);
    thread::sleep(Duration::from_millis(900));
    assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
    assert!(d.wait_for("launcher closed (toggle)", DELAY), "{:?}", d.log());
    let _ = menu.join().unwrap();
    let menu = script(&sway, &["--dmenu"], "e\n\u{e9}\n");
    assert!(d.wait_for_count(SHOWN, 2, DELAY), "{:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "e", "-k", "Return"]).success());
    assert_eq!(menu.join().unwrap(), (EXIT_OK, "e\n".into(), String::new()), "the first e stayed an e");
    let _ = held.wait();
    survives(&mut d, "the dead key");
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn dmenu_client_killed_closes_the_launcher() {
    let (sway, _hypr, d) = boot("launcher-killed", 1, &DaemonOptions::default());
    ready(&d);
    let mut client = UnixStream::connect(socket_path(&sway.runtime)).unwrap();
    client
        .write_all(&encode_request(&Request::Dmenu { prompt: None, lines: vec!["a".into(), "b".into()], flags: DmenuFlags::default() }))
        .unwrap();
    assert!(d.wait_for(SHOWN, DELAY), "{:?}", d.log());
    drop(client); // the script killed (Ctrl-C, a timeout) while its menu is open
    assert!(d.wait_for("the dmenu client hung up", DELAY), "{:?}", d.log());
    assert!(d.wait_for("launcher closed (close)", DELAY), "{:?}", d.log());
    // Nothing left behind: it opens again.
    assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
    assert!(d.wait_for_count(SHOWN, 2, DELAY), "{:?}", d.log());
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn output_unplugged_while_the_launcher_is_open() {
    let sway = Sway::start("launcher-unplug", 3);
    let _hypr = FakeHyprland::start_on_headless(&sway.runtime, SIGNATURE);
    let mut d = start_daemon(&sway);
    ready(&d);
    assert!(d.wait_for("bar placed on HEADLESS-3", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_millis(500)); // the compositor state (focused output) is in
    let menu = script(&sway, &["--dmenu"], "a\nb\n");
    assert!(d.wait_for("launcher shown on HEADLESS-2", DELAY), "on the focused output: {:?}", d.log());
    sway.command("output HEADLESS-2 disable"); // the dock unplugged
    assert!(d.wait_for("launcher closed (output gone)", DELAY), "{:?}", d.log());
    let (code, out, _) = menu.join().unwrap();
    assert_eq!((code, out.as_str()), (EXIT_CANCELLED, ""), "the script sees a cancel");
    assert!(d.wait_for("bar removed from HEADLESS-2", DELAY), "the bar's own logic runs as before: {:?}", d.log());
    assert_eq!(d.exit(Duration::from_millis(300)), None, "the daemon survives");
    sway.command("output HEADLESS-2 enable");
    assert!(d.wait_for_count("bar placed on HEADLESS-2", 2, DELAY), "{:?}", d.log());
    assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
    assert!(d.wait_for_count(SHOWN, 2, DELAY), "the launcher opens again: {:?}", d.log());
}

/// No sway needed: a runtime dir with no daemon in it. Exit 3, not 2: only
/// "unreachable" makes a menu script fall back to another menu.
#[test]
fn alpheus_launch_exits_3_when_the_daemon_is_absent() {
    let dir = std::env::temp_dir().join(format!("alpheus-no-daemon-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut empty: &[u8] = &[];
    let code = run(&[OsString::from("--toggle")], &socket_path(&dir), &mut empty, &mut out, &mut err);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(code, EXIT_UNREACHABLE);
    assert!(String::from_utf8_lossy(&err).contains("not running"), "{}", String::from_utf8_lossy(&err));
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn sigterm_cancels_a_waiting_script_and_removes_the_socket() {
    let (sway, _hypr, mut d) = boot("launcher-sigterm", 1, &DaemonOptions::default());
    ready(&d);
    let menu = script(&sway, &["--dmenu"], "a\nb\n");
    assert!(d.wait_for(SHOWN, DELAY), "{:?}", d.log());
    // A request still being read at shutdown: its connection source holds a
    // LoopHandle clone — the kind of cycle that would keep the listener, and
    // its socket file, alive past the end of `run`.
    let mut slow = UnixStream::connect(socket_path(&sway.runtime)).unwrap();
    slow.write_all(b"alpheus-launcher/1 dm").unwrap();
    thread::sleep(Duration::from_millis(200));
    d.signal(libc::SIGTERM);
    assert_eq!(d.exit(Duration::from_millis(1500)), Some(0), "a clean stop, within the grace period: {:?}", d.log());
    let (code, out, _) = menu.join().unwrap();
    assert_eq!((code, out.as_str()), (EXIT_CANCELLED, ""), "the waiting script sees a cancel, not a cut connection");
    assert!(!socket_path(&sway.runtime).exists(), "the socket file goes with the daemon");
    drop(slow);
}

/// The picture of the box for the docs (`docs/images/launcher.png`): the default theme, three
/// invented apps, a short query, nothing of the session. It always writes the PNG into the test's
/// own run directory and checks it; with `ALPHEUS_DOCS_IMAGE=<file>` it also copies it there.
#[test]
#[ignore = "headless sway, grim and wtype (nix develop)"]
fn a_picture_of_the_launcher_for_the_docs() {
    let (sway, _hypr) = compositor("launcher-picture", 1);
    let app = |name: &str, generic: &str, comment: &str| {
        format!("[Desktop Entry]\nType=Application\nName={name}\nGenericName={generic}\nComment={comment}\nExec=true\n")
    };
    let files = [
        ("alpheus-files.desktop", app("Files", "File Manager", "Browse folders and files")),
        ("alpheus-browser.desktop", app("Browser", "Web Browser", "Browse the web")),
        ("alpheus-editor.desktop", app("Editor", "Text Editor", "Edit text files")),
        ("alpheus-terminal.desktop", app("Terminal", "Terminal Emulator", "Run commands")),
    ];
    let files: Vec<(&str, &str)> = files.iter().map(|(n, c)| (*n, c.as_str())).collect();
    let d = start_daemon_with(&sway, &DaemonOptions { desktop_files: &files, ..DaemonOptions::default() });
    ready(&d);
    let before = sway.screenshot("HEADLESS-1").expect("grim reads the output");
    assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
    assert!(d.wait_for(SHOWN, DELAY), "{:?}", d.log());
    // The query stays on screen: the keyboard (wtype's own) lives as long as the process.
    let typing = wtype_spawn(&sway, &["-s", "300", "e", "-s", "4000", "-k", "Escape"]);
    thread::sleep(Duration::from_millis(1500));
    let after = sway.screenshot("HEADLESS-1").expect("grim reads the output");
    // The box is what changed on the output below the bar (its clock ticks).
    let changed = |x: u32, y: u32| y >= 100 && before.at(x, y) != after.at(x, y);
    let xs: Vec<u32> = (0..after.width).filter(|x| (0..after.height).any(|y| changed(*x, y))).collect();
    let ys: Vec<u32> = (0..after.height).filter(|y| (0..after.width).any(|x| changed(x, *y))).collect();
    let (x0, x1, y0, y1) = (xs[0], xs[xs.len() - 1], ys[0], ys[ys.len() - 1]);
    let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
    assert!(w > 400 && h > 200, "the box, not a flicker: {w}x{h}");
    let picture = sway.runtime.join("launcher.png");
    let grim = Command::new("grim")
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("XDG_RUNTIME_DIR", &sway.runtime)
        .env("WAYLAND_DISPLAY", &sway.wayland)
        .args(["-t", "png", "-g", &format!("{x0},{y0} {w}x{h}")])
        .arg(&picture)
        .status()
        .unwrap();
    assert!(grim.success(), "grim wrote the picture");
    let png = std::fs::read(&picture).unwrap();
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), w, "the picture is the box's width");
    if let Some(to) = std::env::var_os("ALPHEUS_DOCS_IMAGE") {
        std::fs::copy(&picture, to).unwrap();
    }
    drop(typing);
}
