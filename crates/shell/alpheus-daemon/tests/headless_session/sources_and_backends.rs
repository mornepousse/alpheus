//! The launcher sources, and the sway and mango backends.

use super::*;
use std::fmt::Write as _;

/// The fake source's lines (fictional, in a menu script's shape).
fn source_lines() -> Vec<String> {
    ["Apparence · Schéma couleurs · Vibrant", "Captures · Screenshot zone", "Verrouiller"].map(String::from).to_vec()
}

#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn a_source_entry_is_found_by_typing_and_runs_its_whole_line() {
    let (sway, _hypr) = compositor("launcher-source", 1);
    let toml = fake_source(&sway.runtime, "Outils", &source_lines());
    let d = start_daemon_with(&sway, &DaemonOptions { launcher_toml: Some(&toml), ..DaemonOptions::default() });
    ready(&d);
    assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
    assert!(d.wait_for(SHOWN, DELAY), "{:?}", d.log());
    assert!(d.wait_for("launcher sources: 3 entries", DELAY), "{:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "vibrant", "-k", "Return"]).success());
    let marker = sway.runtime.join(FAKE_RUN_MARKER);
    wait_for_file(&marker, DELAY);
    assert_eq!(
        std::fs::read_to_string(&marker).unwrap(),
        "--from-alpheus\nApparence · Schéma couleurs · Vibrant\n",
        "the whole line, one argument"
    );
    assert!(d.wait_for("launcher closed (activated)", DELAY), "{:?}", d.log());
    let history = std::fs::read_to_string(sway.runtime.join("state/alpheus/launcher-history")).unwrap();
    assert!(history.lines().any(|l| l.ends_with("\tsource:Outils:Apparence · Schéma couleurs · Vibrant")), "{history:?}");
    assert!(!d.log().iter().any(|l| l.contains("Vibrant")), "a line reached the log: {:?}", d.log());
}

/// The launcher box once it stops changing (rows below the bar, whose clock may tick): grim
/// every 100 ms until two shots in a row agree.
fn settled_box(sway: &Sway) -> Vec<[u8; 3]> {
    const BELOW_THE_BAR: u32 = 48;
    let shot = || {
        let s = sway.screenshot("HEADLESS-1").expect("grim reads the output");
        (BELOW_THE_BAR..s.height).flat_map(|y| (0..s.width).map(move |x| (x, y))).filter_map(|(x, y)| s.at(x, y)).collect::<Vec<_>>()
    };
    let t = Instant::now();
    let mut last = shot();
    loop {
        thread::sleep(Duration::from_millis(100));
        let next = shot();
        if next == last {
            return next;
        }
        assert!(t.elapsed() < DELAY, "the launcher box never settled");
        last = next;
    }
}

/// An empty query lists today's apps and windows, never a source entry. Watched on
/// screen, never by pressing Return (it would act on the fixture's windows): the box with the
/// entries delivered is the box of an open with no source at all.
#[test]
#[ignore = "headless sway, wtype and grim (nix develop)"]
fn the_empty_query_shows_no_source_entry() {
    let (sway, _hypr) = compositor("launcher-source-empty", 1);
    let toml = fake_source(&sway.runtime, "Outils", &source_lines());
    let d = start_daemon_with(&sway, &DaemonOptions { launcher_toml: Some(&toml), ..DaemonOptions::default() });
    ready(&d);
    assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
    assert!(d.wait_for(SHOWN, DELAY), "{:?}", d.log());
    assert!(d.wait_for("launcher sources: 3 entries", DELAY), "{:?}", d.log());
    let with_entries = settled_box(&sway);
    assert!(wtype(&sway, &["-s", "300", "-k", "Escape"]).success());
    assert!(d.wait_for("launcher closed (escape)", DELAY), "{:?}", d.log());
    // launcher.toml is read at each open: the next one has no source, hence no entries.
    std::fs::write(sway.runtime.join("config/alpheus/launcher.toml"), "").unwrap();
    assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
    assert!(d.wait_for_count(SHOWN, 2, DELAY), "{:?}", d.log());
    let without = settled_box(&sway);
    assert!(with_entries == without, "the empty query listed something more with the source's entries");
    assert!(wtype(&sway, &["-s", "300", "-k", "Escape"]).success());
    assert!(d.wait_for_count("launcher closed (escape)", 2, DELAY), "{:?}", d.log());
    assert_eq!(d.count("launcher sources:"), 1, "the second open read no source");
}

#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn a_hung_source_is_killed_and_nothing_stays_awake() {
    let (sway, _hypr) = compositor("launcher-source-rest", 1);
    // Written first: this script hangs, so `wait_until_executable` cannot run it to rule out a
    // "Text file busy" (a fork elsewhere in this process briefly holding its write descriptor).
    // `fake_source` below writes and runs its own until it executes, long after any such fork has
    // exec'd and let go of this one's.
    let pid_file = sway.runtime.join("slow-source-child.pid");
    let slow = sway.runtime.join("bin/fake-list-slow");
    std::fs::create_dir_all(sway.runtime.join("bin")).unwrap();
    let body = format!(
        "#!/bin/sh\n# A fake source that hangs (never a real menu).\nsleep 30 &\necho $! > '{}'\necho 'Lent · Une'\nwait\n",
        pid_file.display()
    );
    std::fs::write(&slow, body).unwrap();
    std::fs::set_permissions(&slow, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut toml = fake_source(&sway.runtime, "Outils", &source_lines());
    let run = sway.runtime.join("bin/fake-run");
    let _ = write!(
        toml,
        "[[sources]]\nname = \"Lent\"\nlist = [{:?}]\nrun = [{:?}, \"{{line}}\"]\n",
        slow.display().to_string(),
        run.display().to_string()
    );
    // A quiet bar (the clock only), as every rest test: the default modules tick (resources, 2 s).
    let options = DaemonOptions { bar_toml: Some(CLOCK_BAR), launcher_toml: Some(&toml), ..DaemonOptions::default() };
    let d = start_daemon_with(&sway, &options);
    ready(&d);
    let threads = d.threads();
    assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
    assert!(d.wait_for(SHOWN, DELAY), "{:?}", d.log());
    assert!(d.wait_for("launcher source \"Lent\": timed out after 1 s, 1 lines kept", DELAY), "{:?}", d.log());
    assert!(d.wait_for("launcher sources: 4 entries", DELAY), "the hung source's line kept: {:?}", d.log());
    let child = wait_for_pid_file(&pid_file, DELAY);
    let t = Instant::now();
    while process_alive(child) {
        assert!(t.elapsed() < Duration::from_secs(2), "the hung source's child {child} survived");
        thread::sleep(Duration::from_millis(20));
    }
    assert!(wtype(&sway, &["-s", "300", "-k", "Escape"]).success());
    assert!(d.wait_for("launcher closed (escape)", DELAY), "{:?}", d.log());
    let t = Instant::now();
    while d.threads() != threads {
        assert!(t.elapsed() < Duration::from_secs(2), "{} threads, {threads} before the open", d.threads());
        thread::sleep(Duration::from_millis(20));
    }
    // The scrim gone, the pointer enters what lies beneath: one event, with or without sources
    // (an open with none shows it too). Let it land, as the other rest tests do.
    sway.hover(640, 400);
    thread::sleep(Duration::from_millis(500));
    assert_at_rest(&d, "at rest after an open that ran sources");
}

/// The Sway fixtures come from THIS isolated headless sway, never the user's
/// session. Two outputs; on workspace 1, two windows (a then b, a focused last); on the named
/// workspace "music", a floating c (urgent) and d moved to the scratchpad. With
/// ALPHEUS_CAPTURE_SWAY=<directory>, writes the three replies there (once, to make them); always checks
/// that the live replies give the state the committed fixtures give, ids and output names aside.
#[test]
#[ignore = "headless sway (nix develop)"]
fn sway_fixtures_match_a_live_headless_sway() {
    let sway = Sway::start("sway-fixtures", 2);
    let _a = TestWindow::open(&sway, "fixture-a", "Fixture A");
    let _b = TestWindow::open(&sway, "fixture-b", "Fixture B");
    sway.command("workspace music");
    let _c = TestWindow::open(&sway, "fixture-c", "Fixture C");
    sway.command("floating enable");
    let _d = TestWindow::open(&sway, "fixture-d", "Fixture D");
    sway.command("move scratchpad");
    sway.command("workspace 1");
    sway.command("[app_id=fixture-a] focus");
    sway.command("[app_id=fixture-c] urgent enable");
    let workspaces = sway.ipc_raw(1, b"");
    let tree = sway.ipc_raw(4, b"");
    let refused = sway.ipc_raw(2, b"[\"no-such-event\"]");
    let fixtures = common::fixtures::of("alpheus-compositor");
    if let Some(dir) = std::env::var_os("ALPHEUS_CAPTURE_SWAY") {
        let dir = Path::new(&dir);
        std::fs::write(dir.join("sway-workspaces.json"), &workspaces).unwrap();
        std::fs::write(dir.join("sway-tree.json"), &tree).unwrap();
        std::fs::write(dir.join("sway-subscribe-refused.json"), &refused).unwrap();
    }
    let read = |name: &str| std::fs::read(fixtures.join(name)).unwrap_or_else(|e| panic!("{name}: {e} (capture first)"));
    let live = alpheus_compositor::models::sway::state(&workspaces, &tree).unwrap();
    let fixture = alpheus_compositor::models::sway::state(&read("sway-workspaces.json"), &read("sway-tree.json")).unwrap();
    let shape = |e: &alpheus_compositor::state::compositor_state::CompositorState| {
        let tops: Vec<_> = e.toplevels.iter().map(|t| (t.class.clone(), t.title.clone(), t.workspace.clone(), t.focused)).collect();
        // Which of the two headless outputs sway calls HEADLESS-1 is its own (1.12 and 1.9 differ):
        // the outputs compare by first appearance, the grouping of workspaces is what the fixtures pin.
        let mut seen: Vec<String> = Vec::new();
        let mut workspaces = e.workspaces.clone();
        for w in &mut workspaces {
            let at = seen.iter().position(|o| *o == w.output).unwrap_or_else(|| {
                seen.push(w.output.clone());
                seen.len() - 1
            });
            w.output = format!("output-{at}");
        }
        (workspaces, e.window.clone(), tops)
    };
    assert_eq!(shape(&live), shape(&fixture), "the committed fixtures still describe what this sway sends");
    assert!(con_id(&tree, "fixture-a").is_some());
    let refusal: serde_json::Value = serde_json::from_slice(&refused).unwrap();
    assert_eq!(refusal.get("success").and_then(|s| s.as_bool()), Some(false), "{refusal}");
}

/// The bar of the backend tests: workspaces at the left edge, then the title, the clock at the right.
const BACKEND_BAR: &str = "modules = [\"workspaces\", \"window\", \"clock\"]\n";

/// On the isolated headless sway, read as the compositor ($SWAYSOCK of
/// THIS sway), the bar shows the focused window's title, a click on workspace 1 runs `alpheus-wm
/// workspace 1 HEADLESS-1` (a fake alpheus-wm), and the title goes with the window.
#[test]
#[ignore = "headless sway (nix develop)"]
fn under_sway_the_bar_shows_the_workspaces_and_the_title() {
    let sway = Sway::start("sway-bar", 1);
    let window = TestWindow::open(&sway, "alpheus-test", "Fixture window");
    fake_recorder(&sway, "alpheus-wm");
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(BACKEND_BAR), backend: Backend::Sway, ..DaemonOptions::default() });
    assert!(d.wait_for("compositor: Sway ($SWAYSOCK)", DELAY), "{:?}", d.log());
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    assert!(sway.wait_for_screen("HEADLESS-1", |s| ink(s, 48, 400) > 30), "the window's title is drawn");
    sway.click(12, 10, "button1"); // column 1: workspace 1's cell
    assert!(
        wait_until(|| recorded(&sway, "alpheus-wm").iter().any(|l| l == "alpheus-wm workspace 1 HEADLESS-1")),
        "{:?} {:?}",
        recorded(&sway, "alpheus-wm"),
        d.log()
    );
    sway.command("[app_id=alpheus-test] kill");
    assert!(wait_until(|| window.is_closed()), "sway closed the test window");
    assert!(sway.wait_for_screen("HEADLESS-1", |s| ink(s, 48, 400) == 0), "the title went with the window");
    assert!(d.log().iter().all(|l| !l.contains("compositor source down")), "{:?}", d.log());
}

/// Under Sway the launcher lists the window; Enter on it runs `alpheus-wm focus-window
/// id:<its con_id>` (a fake alpheus-wm).
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn under_sway_the_launcher_lists_and_focuses_a_window() {
    let sway = Sway::start("sway-launcher", 1);
    let _window = TestWindow::open(&sway, "alpheus-test", "Fixture window");
    let id = con_id(&sway.ipc_raw(4, b""), "alpheus-test").expect("the window in this sway's tree");
    fake_recorder(&sway, "alpheus-wm");
    let d = start_daemon_with(&sway, &DaemonOptions { backend: Backend::Sway, ..DaemonOptions::default() });
    ready(&d);
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
    assert!(d.wait_for(SHOWN, DELAY), "{:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "Fixture", "-k", "Return"]).success());
    let expected = format!("alpheus-wm focus-window id:{id}");
    assert!(wait_until(|| recorded(&sway, "alpheus-wm").contains(&expected)), "{:?} {:?}", recorded(&sway, "alpheus-wm"), d.log());
}

/// Launcher 2, `--windows`: the switcher opens on the previous window (Enter focuses it), a second
/// `--windows` while it is open steps to the next one, and none of it scans. Three windows opened
/// in order a, b, c: Sway's order is b, a, c (the fake `alpheus-wm` focuses nothing, so it stays). A
/// `--windows` right after the open is the press-bind refire and is ignored; past
/// the debounce two quick ones step twice.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn windows_focuses_the_previous_window_then_steps() {
    let sway = Sway::start("launcher-windows", 1);
    let _a = TestWindow::open(&sway, "alpheus-a", "Fixture a");
    let _b = TestWindow::open(&sway, "alpheus-b", "Fixture b");
    let _c = TestWindow::open(&sway, "alpheus-c", "Fixture c");
    let tree = sway.ipc_raw(4, b"");
    let id = |app: &str| con_id(&tree, app).unwrap_or_else(|| panic!("{app} in this sway's tree"));
    let (b, c) = (id("alpheus-b"), id("alpheus-c"));
    fake_recorder(&sway, "alpheus-wm");
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(BACKEND_BAR), backend: Backend::Sway, ..DaemonOptions::default() });
    ready(&d);
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    // The compositor thread has read the tree once the focused window's title is drawn.
    assert!(sway.wait_for_screen("HEADLESS-1", |s| ink(s, 48, 400) > 30), "the title is drawn: {:?}", d.log());
    assert_eq!(launcher(&sway, &Request::Windows), Reply::Done);
    assert!(d.wait_for(SHOWN, DELAY), "{:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "-k", "Return"]).success());
    let first = format!("alpheus-wm focus-window id:{b}");
    assert!(wait_until(|| recorded(&sway, "alpheus-wm").contains(&first)), "{:?} {:?}", recorded(&sway, "alpheus-wm"), d.log());
    assert!(d.wait_for("launcher closed (activated)", DELAY), "{:?}", d.log());
    // Again: a `--windows` at once (ignored: b stays), then past the debounce two in a row step
    // from b to a to c. Without the debounce: b, a, c, b.
    assert_eq!(launcher(&sway, &Request::Windows), Reply::Done);
    assert!(d.wait_for_count(SHOWN, 2, DELAY), "{:?}", d.log());
    assert_eq!(launcher(&sway, &Request::Windows), Reply::Done);
    thread::sleep(Duration::from_millis(300));
    assert_eq!(launcher(&sway, &Request::Windows), Reply::Done);
    assert_eq!(launcher(&sway, &Request::Windows), Reply::Done);
    assert!(wtype(&sway, &["-s", "300", "-k", "Return"]).success());
    let second = format!("alpheus-wm focus-window id:{c}");
    assert!(wait_until(|| recorded(&sway, "alpheus-wm").contains(&second)), "{:?} {:?}", recorded(&sway, "alpheus-wm"), d.log());
    assert!(d.wait_for_count("launcher closed (activated)", 2, DELAY), "{:?}", d.log());
    assert_eq!(d.count(SCAN_STARTED), 0, "the switcher scans nothing: {:?}", d.log());
    // The control: an apps open logs that line, so the zero above can go red.
    assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
    assert!(d.wait_for_count(SHOWN, 3, DELAY), "{:?}", d.log());
    assert!(d.wait_for(SCAN_STARTED, DELAY), "an apps open scans: {:?}", d.log());
}

/// With both of the box's buffers still held by the compositor, a draw waits for a
/// release instead of allocating, and is done then. Three `--windows` sent back to back go round
/// the three windows to where two paced ones led: the screen must show that last selection, not a
/// frame left behind by the burst.
#[test]
#[ignore = "headless sway (nix develop)"]
fn back_to_back_steps_end_on_the_last_selection_drawn() {
    let sway = Sway::start("launcher-coalesce", 1);
    let _windows: Vec<_> =
        ["a", "b", "c"].iter().map(|n| TestWindow::open(&sway, &format!("alpheus-{n}"), &format!("Fixture {n}"))).collect();
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(BACKEND_BAR), backend: Backend::Sway, ..DaemonOptions::default() });
    ready(&d);
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    assert!(sway.wait_for_screen("HEADLESS-1", |s| ink(s, 48, 400) > 30), "the title is drawn: {:?}", d.log());
    // Below the bar: the box alone changes with the selection (the bar's clock may tick).
    let below_bar = || {
        let s = sway.screenshot("HEADLESS-1").expect("a screenshot");
        (60..s.height).flat_map(|y| (0..s.width).map(move |x| (x, y))).map(|(x, y)| s.at(x, y).unwrap_or_default()).collect::<Vec<_>>()
    };
    let step = || assert_eq!(launcher(&sway, &Request::Windows), Reply::Done);
    step();
    assert!(d.wait_for(SHOWN, DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_millis(300)); // past the open's debounce
    let first = below_bar();
    step();
    thread::sleep(Duration::from_millis(300));
    step();
    thread::sleep(Duration::from_millis(300));
    let paced = below_bar();
    assert_ne!(paced, first, "two steps moved the selection");
    // Round the three windows at once, back to the same selection.
    step();
    step();
    step();
    thread::sleep(Duration::from_millis(500));
    assert!(below_bar() == paced, "after a burst of three steps the box shows the selection two paced steps showed");
}

/// Under Mango (a fake socket serving the real captures, outputs renamed after headless
/// sway's), the two watch lines, the active output's title, a click on tag 1 runs `alpheus-wm
/// workspace 1 HEADLESS-1`.
#[test]
#[ignore = "headless sway (nix develop)"]
fn under_mango_the_bar_reads_the_fake_mangos_tags() {
    let sway = Sway::start("mango-bar", 1);
    let mango = FakeMango::start(&sway.runtime);
    fake_recorder(&sway, "alpheus-wm");
    let d = start_daemon_with(
        &sway,
        &DaemonOptions { bar_toml: Some(BACKEND_BAR), backend: Backend::Mango(&mango.socket), ..DaemonOptions::default() },
    );
    assert!(d.wait_for("compositor: Mango ($MANGO_INSTANCE_SIGNATURE)", DELAY), "{:?}", d.log());
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    assert!(wait_until(|| mango.requests() == ["watch all-clients", "watch all-monitors"]), "{:?}", mango.requests());
    assert!(sway.wait_for_screen("HEADLESS-1", |s| ink(s, 48, 400) > 30), "Terminal 2, the active output's client");
    sway.click(12, 10, "button1");
    assert!(
        wait_until(|| recorded(&sway, "alpheus-wm").iter().any(|l| l == "alpheus-wm workspace 1 HEADLESS-1")),
        "{:?} {:?}",
        recorded(&sway, "alpheus-wm"),
        d.log()
    );
    assert!(d.log().iter().all(|l| !l.contains("compositor source down")), "{:?}", d.log());
}

/// The pixels of the bar inked in `colour`.
fn inked_pixels(s: &Ppm, colour: [u8; 3]) -> Vec<(u32, u32)> {
    (0..BAR_HEIGHT)
        .flat_map(|y| (0..s.width).map(move |x| (x, y)))
        .filter(|&(x, y)| s.at(x, y).is_some_and(|p| inked_in(p, colour)))
        .collect()
}

/// Under Mango, the keyboard module alone: `󰌌 us` in the bar's ink (4 cells, ≈ 34 px, nothing in
/// the accent), then Mango's next snapshot says `French (AZERTY)` in `resize`: `󰌌 fr` keeps its
/// width with other letters, and ` resize` follows in the accent (6 letters, ≈ 50 px).
#[test]
#[ignore = "headless sway (nix develop)"]
fn keyboard_under_mango_shows_the_layout_and_follows_a_change() {
    let (sway, mango, d) = mango_keyboard_daemon("kb-mango", "modules = [\"keyboard\"]\n");
    let dark = preset("catppuccin").unwrap().dark;
    let (fg, accent) = (rgb(dark.fg), rgb(dark.accent));
    let us = Cell::new(None);
    let shown = sway.wait_for_screen("HEADLESS-1", |s| {
        us.set(on_the_bar(s, fg));
        us.get().is_some_and(|(x0, x1)| (22..=38).contains(&(x1 - x0)))
    });
    assert!(shown, "the glyph and two letters: {:?} {:?}", us.get(), d.log());
    let before = sway.screenshot("HEADLESS-1").expect("grim");
    assert_eq!(on_the_bar(&before, accent), None, "the default mode is not shown");
    let (_, us_end) = us.get().unwrap();
    mango.push_monitors("mango-monitors-layout-fr.json");
    let mode = Cell::new(None);
    let changed = sway.wait_for_screen("HEADLESS-1", |s| {
        mode.set(on_the_bar(s, accent));
        mode.get().is_some()
    });
    assert!(changed, "the mode drawn after the push: {:?}", d.log());
    let after = sway.screenshot("HEADLESS-1").expect("grim");
    let (m0, m1) = on_the_bar(&after, accent).expect("the mode stays");
    assert!((40..=56).contains(&(m1 - m0)), "` resize`, six letters: {m0}..{m1}");
    let (f0, f1) = on_the_bar(&after, fg).expect("the layout stays");
    assert!((22..=38).contains(&(f1 - f0)), "still the glyph and two letters (short): {f0}..{f1}");
    assert!(f1.abs_diff(us_end) <= 4 && m0 > f1, "the mode after the layout: {f0}..{f1} then {m0}..{m1}");
    assert_ne!(inked_pixels(&before, fg), inked_pixels(&after, fg), "other letters: fr, not us");
    assert!(d.log().iter().all(|l| !l.contains("compositor source down")), "{:?}", d.log());
}

/// With the keyboard module, a snapshot that changes only the layout and the mode (the active
/// output unchanged) is drawn: the bar's redraw check reads both.
#[test]
#[ignore = "headless sway (nix develop)"]
fn keyboard_under_mango_draws_a_layout_only_change() {
    let (sway, mango, d) = mango_keyboard_daemon("kb-mango-only", "modules = [\"keyboard\"]\n");
    let accent = rgb(preset("catppuccin").unwrap().dark.accent);
    let fg = rgb(preset("catppuccin").unwrap().dark.fg);
    assert!(sway.wait_for_screen("HEADLESS-1", |s| on_the_bar(s, fg).is_some()), "the layout drawn: {:?}", d.log());
    mango.push_monitors("mango-monitors-layout-fr-only.json");
    assert!(sway.wait_for_screen("HEADLESS-1", |s| on_the_bar(s, accent).is_some()), "` resize` drawn: {:?}", d.log());
}

/// Without the keyboard module, a snapshot that changes only the layout and the mode publishes
/// nothing: the loop does not wake. A snapshot that changes the active output then does wake it,
/// so the watch was live all along.
#[test]
#[ignore = "headless sway (nix develop)"]
fn keyboard_off_under_mango_redraws_nothing_on_a_layout_change() {
    let (_sway, mango, d) = mango_keyboard_daemon("kb-mango-off", "modules = [\"workspaces\", \"window\"]\n");
    // The loop's clock turns each minute whatever the modules: the 1.5 s window ends before it.
    away_from_the_minute_until(54);
    let before = quiet_loop(&d);
    mango.push_monitors("mango-monitors-layout-fr-only.json");
    thread::sleep(Duration::from_millis(1500));
    assert_eq!(d.main_thread_wakeups().saturating_sub(before), 0, "a layout change woke the loop: {:?}", d.log());
    let before = d.main_thread_wakeups();
    mango.push_monitors("mango-monitors-layout-fr.json");
    assert!(wait_until(|| d.main_thread_wakeups() > before), "the active output's change reached the loop: {:?}", d.log());
}

/// Sway's configuration for the keyboard tests: a `resize` mode (Sway defines modes only while
/// it reads its configuration).
const SWAY_RESIZE_MODE: &str = "mode \"resize\" {\n    bindsym Escape mode default\n}\n";

/// The keyboard module alone on the isolated Sway read as the compositor, catppuccin dark with
/// `module_colors = "none"`. Its virtual keyboard (English (US), then French) is there before the
/// daemon, so the session's GET_INPUTS names it. Returned once `󰌌 us` is drawn, with the span of
/// the bar's ink.
fn sway_keyboard_daemon(name: &str) -> (Sway, common::VirtualKeyboard, Daemon, (u32, u32)) {
    let sway = Sway::start_with_config(name, 1, SWAY_RESIZE_MODE);
    let keyboard = sway.keyboard();
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("theme.toml"), "theme = \"catppuccin\"\nmode = \"dark\"\nmodule_colors = \"none\"\n").unwrap();
    let d = start_daemon_with(
        &sway,
        &DaemonOptions { bar_toml: Some("modules = [\"keyboard\"]\n"), backend: Backend::Sway, ..DaemonOptions::default() },
    );
    assert!(d.wait_for("compositor: Sway ($SWAYSOCK)", DELAY), "{:?}", d.log());
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    let fg = rgb(preset("catppuccin").unwrap().dark.fg);
    let us = Cell::new(None);
    let shown = sway.wait_for_screen("HEADLESS-1", |s| {
        us.set(on_the_bar(s, fg));
        us.get().is_some_and(|(x0, x1)| (22..=38).contains(&(x1 - x0)))
    });
    assert!(shown, "the glyph and two letters from GET_INPUTS: {:?} {:?}", us.get(), d.log());
    (sway, keyboard, d, us.get().unwrap())
}

/// Under Sway: `󰌌 us` from GET_INPUTS, then the harness switches the layout on its private socket
/// (`xkb_switch_layout next`) and Sway's `input` event brings `󰌌 fr`: the same width, other
/// letters, no mode (Sway names none before its first `mode` event).
#[test]
#[ignore = "headless sway (nix develop)"]
fn keyboard_under_sway_follows_a_layout_switch() {
    let (sway, _keyboard, d, (_, us_end)) = sway_keyboard_daemon("kb-sway");
    let dark = preset("catppuccin").unwrap().dark;
    let (fg, accent) = (rgb(dark.fg), rgb(dark.accent));
    let before = sway.screenshot("HEADLESS-1").expect("grim");
    assert_eq!(on_the_bar(&before, accent), None, "no mode before the first mode event");
    let us = inked_pixels(&before, fg);
    sway.command("input type:keyboard xkb_switch_layout next");
    let changed = sway.wait_for_screen("HEADLESS-1", |s| inked_pixels(s, fg) != us && on_the_bar(s, fg).is_some());
    assert!(changed, "the layout switch drawn: {:?}", d.log());
    let after = sway.screenshot("HEADLESS-1").expect("grim");
    let (f0, f1) = on_the_bar(&after, fg).expect("the layout stays");
    assert!((22..=38).contains(&(f1 - f0)) && f1.abs_diff(us_end) <= 4, "the glyph and two letters, fr: {f0}..{f1}");
    assert_eq!(on_the_bar(&after, accent), None, "still no mode");
    assert!(d.log().iter().all(|l| !l.contains("compositor source down")), "{:?}", d.log());
}

/// Under Sway, the harness enters the `resize` mode: ` resize` follows `󰌌 us` in the accent; back
/// to `default`, the mode goes.
#[test]
#[ignore = "headless sway (nix develop)"]
fn keyboard_under_sway_shows_a_mode() {
    let (sway, _keyboard, d, (_, us_end)) = sway_keyboard_daemon("kb-sway-mode");
    let accent = rgb(preset("catppuccin").unwrap().dark.accent);
    sway.command("mode resize");
    let mode = Cell::new(None);
    let shown = sway.wait_for_screen("HEADLESS-1", |s| {
        mode.set(on_the_bar(s, accent));
        mode.get().is_some()
    });
    assert!(shown, "the mode drawn: {:?}", d.log());
    let after = sway.screenshot("HEADLESS-1").expect("grim");
    let (m0, m1) = on_the_bar(&after, accent).expect("the mode stays");
    assert!((40..=56).contains(&(m1 - m0)) && m0 > us_end, "` resize`, six letters after `us`: {m0}..{m1}");
    sway.command("mode default");
    assert!(sway.wait_for_screen("HEADLESS-1", |s| on_the_bar(s, accent).is_none()), "the default mode is not shown: {:?}", d.log());
    assert!(d.log().iter().all(|l| !l.contains("compositor source down")), "{:?}", d.log());
}

/// Runs the REAL `alpheus-wm` against THIS test's sway: the environment is cleared, `SWAYSOCK` is
/// the disposable sway's own socket (never the session's) and PATH is the dev shell's, which holds
/// the real `swaymsg`. Returns the exit code.
fn real_alpheus_wm(sway: &Sway, args: &[&str]) -> i32 {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../alpheus-launch/alpheus-wm");
    Command::new("/bin/sh")
        .arg(script)
        .args(args)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("SWAYSOCK", sway.ipc_path())
        .status()
        .unwrap()
        .code()
        .unwrap()
}

/// The focused workspace's number and the focused window's app id, read back from the sway.
fn focused_workspace_and_window(sway: &Sway) -> (Option<u64>, Option<String>) {
    fn focused_app(v: &serde_json::Value) -> Option<String> {
        if v.get("focused").and_then(|f| f.as_bool()) == Some(true) {
            return v.get("app_id").and_then(|a| a.as_str()).map(String::from);
        }
        ["nodes", "floating_nodes"].iter().flat_map(|k| v.get(*k).and_then(|n| n.as_array()).into_iter().flatten()).find_map(focused_app)
    }
    let workspaces: serde_json::Value = serde_json::from_slice(&sway.ipc_raw(1, b"")).unwrap();
    let num = workspaces
        .as_array()
        .into_iter()
        .flatten()
        .find(|w| w.get("focused").and_then(|f| f.as_bool()) == Some(true))
        .and_then(|w| w.get("num").and_then(|n| n.as_u64()));
    let tree: serde_json::Value = serde_json::from_slice(&sway.ipc_raw(4, b"")).unwrap();
    (num, focused_app(&tree))
}

/// The name of the workspace sway has focused (a named one has no number to compare).
fn focused_workspace_name(sway: &Sway) -> Option<String> {
    let workspaces: serde_json::Value = serde_json::from_slice(&sway.ipc_raw(1, b"")).unwrap();
    workspaces
        .as_array()?
        .iter()
        .find(|w| w.get("focused").and_then(|f| f.as_bool()) == Some(true))
        .and_then(|w| w.get("name").and_then(|n| n.as_str()).map(String::from))
}

/// The shipped `alpheus-wm`, not a fake, drives a real sway: a workspace click lands on that
/// workspace and `focus-window id:<con_id>` focuses that window. (Everything else of the script
/// runs against fakes in `crates/shell/alpheus-launch/tests/alpheus_wm.rs`.)
#[test]
#[ignore = "headless sway (nix develop)"]
fn the_real_alpheus_wm_moves_a_real_sway() {
    let sway = Sway::start("real-alpheus-wm", 1);
    assert_eq!(focused_workspace_and_window(&sway).0, Some(1));
    assert_eq!(real_alpheus_wm(&sway, &["workspace", "2", "HEADLESS-1"]), 0);
    assert!(wait_until(|| focused_workspace_and_window(&sway).0 == Some(2)), "{:?}", focused_workspace_and_window(&sway));
    assert_eq!(real_alpheus_wm(&sway, &["workspace", "name:music"]), 0);
    assert!(wait_until(|| focused_workspace_name(&sway).as_deref() == Some("music")), "{:?}", focused_workspace_name(&sway));
    assert_eq!(real_alpheus_wm(&sway, &["workspace", "1"]), 0);
    assert!(wait_until(|| focused_workspace_and_window(&sway).0 == Some(1)));

    let _a = TestWindow::open(&sway, "wm-a", "A");
    let _b = TestWindow::open(&sway, "wm-b", "B");
    assert!(wait_until(|| focused_workspace_and_window(&sway).1.as_deref() == Some("wm-b")), "{:?}", focused_workspace_and_window(&sway));
    let id = con_id(&sway.ipc_raw(4, b""), "wm-a").expect("wm-a in this sway's tree");
    assert_eq!(real_alpheus_wm(&sway, &["focus-window", &format!("id:{id}")]), 0);
    assert!(wait_until(|| focused_workspace_and_window(&sway).1.as_deref() == Some("wm-a")), "{:?}", focused_workspace_and_window(&sway));
    // A reference of the wrong shape reaches the sway as nothing: exit 2, focus unchanged.
    assert_eq!(real_alpheus_wm(&sway, &["focus-window", "id:1;exit"]), 2);
    assert_eq!(focused_workspace_and_window(&sway).1.as_deref(), Some("wm-a"));
}
