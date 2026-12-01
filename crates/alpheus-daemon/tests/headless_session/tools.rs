//! The Tools menu and its panel.

use super::*;

// ---- the Tools menu  ----
//
// Each test names only fake scripts (never a real tool). Assertions are recorders and log lines,
// never drawn text (the rows are pinned by the view's snapshots).

/// A daemon on the Sway-less default (fake Hyprland) with this launcher.toml.
fn tools_daemon(name: &str, launcher_toml: &str) -> (Sway, FakeHyprland, Daemon) {
    let (sway, hypr, d) = boot(name, 1, &DaemonOptions { launcher_toml: Some(launcher_toml), ..DaemonOptions::default() });
    ready(&d);
    (sway, hypr, d)
}

/// `--tools` opens with no scan; a second one inside the debounce changes nothing, one past it
/// closes; a plain Toggle (the control) scans.
#[test]
#[ignore = "headless sway (nix develop)"]
fn tools_opens_with_no_scan_and_toggles() {
    let (sway, _hypr, mut d) =
        tools_daemon("tools-toggle", "[tools]\nbuiltins = false\n[[tools.entry]]\nname = \"Plain\"\nrun = [\"x\"]\n");
    // Both requests are written before either reply is read: the second reaches the daemon inside
    // the first's debounce however slow the machine is.
    assert_eq!(launcher_pair(&sway, &Request::Tools, &Request::Tools), (Reply::Done, Reply::Done));
    assert!(d.wait_for(SHOWN, DELAY), "{:?}", d.log());
    assert!(d.wait_for("launcher: --tools debounced", DELAY), "the second --tools was ignored, not lost: {:?}", d.log());
    thread::sleep(Duration::from_millis(100));
    assert_eq!(d.count("launcher closed ("), 0, "the quick second --tools must not close it: {:?}", d.log());
    thread::sleep(PAST_DEBOUNCE);
    assert_eq!(launcher(&sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for("launcher closed (toggle)", DELAY), "{:?}", d.log());
    assert_eq!(d.count(SCAN_STARTED), 0, "the Tools menu alone scans nothing: {:?}", d.log());
    // The control: a Toggle opens the apps launcher, which logs the scan line.
    assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
    assert!(d.wait_for_count(SHOWN, 2, DELAY), "{:?}", d.log());
    assert!(d.wait_for(SCAN_STARTED, DELAY), "an apps open scans: {:?}", d.log());
    assert_eq!(d.exit(Duration::from_millis(100)), None, "the bar keeps running");
}

/// The Keybindings level on the harness's own Sway: `binds_files` names an invented config in the
/// test's runtime folder (a `set` variable, a mode, an include glob); `/keybindings` and Enter open
/// the level and the log counts the fixture's binds and groups; the binds' `exec` names a recorder
/// on the private `PATH` that never runs; Esc goes back to the panel, a second Esc closes the box.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn binds_on_sway_lists_the_fixture() {
    let sway = Sway::start("binds-sway", 1);
    fake_recorder(&sway, "fake-binds");
    let dir = sway.runtime.join("sway-binds");
    std::fs::create_dir_all(dir.join("binds.d")).unwrap();
    let config = dir.join("config");
    std::fs::write(
        &config,
        "# Invented Sway bindings for the headless test.\nset $mod Mod4\nset $rec fake-binds\n\
         bindsym $mod+Return exec $rec one\nbindsym --locked $mod+Shift+q kill\n\
         mode \"resize\" {\n    bindsym h resize shrink width 10px\n    bindsym Escape mode \"default\"\n}\n\
         bindsym $mod+r mode \"resize\"\ninclude ./binds.d/*\n",
    )
    .unwrap();
    std::fs::write(dir.join("binds.d/a.conf"), "# ── Workspaces ──\nbindsym $mod+1 workspace number 1\nbindcode $mod+10 exec $rec two\n")
        .unwrap();
    let toml = format!("[tools]\nbinds_files = [{:?}]\n", config.display().to_string());
    let d = start_daemon_with(&sway, &DaemonOptions { launcher_toml: Some(&toml), backend: Backend::Sway, ..DaemonOptions::default() });
    ready(&d);
    assert_eq!(launcher(&sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for(SHOWN, DELAY), "{:?}", d.log());
    let typing =
        wtype_spawn(&sway, &["-s", "300", "/keybindings", "-k", "Return", "-s", "1500", "-k", "Escape", "-s", "1500", "-k", "Escape"]);
    assert!(d.wait_for("tools: binds shown (7 binds, 3 groups)", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_millis(1200));
    assert_eq!(d.count("launcher closed ("), 0, "the first Esc goes back to the panel: {:?}", d.log());
    assert!(typing.wait().unwrap().success());
    assert!(d.wait_for("launcher closed (escape)", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_millis(300));
    let log = d.log();
    assert!(recorded(&sway, "fake-binds").is_empty(), "a listed bind never runs: {log:?}");
    assert!(!log.iter().any(|l| l.contains("tools: binds cut") || l.contains("not understood")), "{log:?}");
    assert!(log.iter().all(|l| !l.contains("fake-binds") && !l.contains("Super+")), "never a bind: {log:?}");
}

/// `alpheus-launch --binds` on the harness's own Sway: the Keybindings level opens alone (no scan),
/// the log counts the fixture's binds; a second `--binds` past the debounce closes the box; a
/// third opens it again and one Esc closes it (no panel beneath).
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn binds_verb_opens_and_toggles() {
    let sway = Sway::start("binds-verb", 1);
    let config = sway.runtime.join("binds-verb.conf");
    std::fs::write(&config, "# Invented Sway bindings.\nset $mod Mod4\nbindsym $mod+Return exec foo-term\nbindsym $mod+q kill\n").unwrap();
    let toml = format!("[tools]\nbinds_files = [{:?}]\n", config.display().to_string());
    let mut d = start_daemon_with(&sway, &DaemonOptions { launcher_toml: Some(&toml), backend: Backend::Sway, ..DaemonOptions::default() });
    ready(&d);
    assert_eq!(launcher(&sway, &Request::Binds), Reply::Done);
    assert!(d.wait_for(SHOWN, DELAY), "{:?}", d.log());
    assert!(d.wait_for("tools: binds shown (2 binds, 1 groups)", DELAY), "{:?}", d.log());
    thread::sleep(PAST_DEBOUNCE);
    assert_eq!(launcher(&sway, &Request::Binds), Reply::Done);
    assert!(d.wait_for("launcher closed (toggle)", DELAY), "{:?}", d.log());
    assert_eq!(launcher(&sway, &Request::Binds), Reply::Done);
    assert!(d.wait_for_count(SHOWN, 2, DELAY), "{:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "-k", "Escape"]).success());
    assert!(d.wait_for("launcher closed (escape)", DELAY), "one Esc closes a --binds open: {:?}", d.log());
    assert_eq!(d.count(SCAN_STARTED), 0, "the level alone scans nothing: {:?}", d.log());
    assert!(d.log().iter().all(|l| !l.contains("foo-term") && !l.contains("Super+")), "never a bind: {:?}", d.log());
    assert_eq!(d.exit(Duration::from_millis(100)), None, "the bar keeps running");
}

/// `--binds` where no dialect reads the compositor (the fake Hyprland): refused with its text,
/// nothing opened.
#[test]
#[ignore = "headless sway (nix develop)"]
fn binds_verb_is_refused_on_hyprland() {
    let (sway, _hypr, mut d) = tools_daemon("binds-refused", "");
    assert_eq!(launcher(&sway, &Request::Binds), Reply::Error("no key bindings source for this compositor".into()));
    thread::sleep(Duration::from_millis(300));
    assert_eq!(d.count(SHOWN), 0, "{:?}", d.log());
    assert_eq!(d.exit(Duration::from_millis(100)), None, "the bar keeps running");
}

/// A category, an entry with fixed choices and `run = [rec, "fixed", "{choice}"]`: the argv the
/// recorder gets is one element per line, the choice whole (`a b`, `it's "q"`), never split or quoted.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn tools_drills_runs_and_keeps_argv_whole() {
    let (sway, _hypr) = compositor("tools-argv", 1);
    let rec = fake_argv_recorder(&sway, "argv-rec");
    let toml = format!(
        "[tools]\nbuiltins = false\n[[tools.category]]\nname = \"Fake\"\n[[tools.entry]]\nname = \"Pick\"\ncategory = \"Fake\"\n\
         run = [\"{}\", \"fixed\", \"{{choice}}\"]\nchoices = [\"a b\", \"it's \\\"q\\\"\", \"c\"]\n",
        rec.display()
    );
    let d = start_daemon_with(&sway, &DaemonOptions { launcher_toml: Some(&toml), ..DaemonOptions::default() });
    ready(&d);
    // Return (the entry's choices: the panel's first tool), Down, Down, Return: the third choice.
    tools_open_and_type(&sway, &d, 1, &["-k", "Return", "-k", "Down", "-k", "Down", "-k", "Return"]);
    assert!(wait_until(|| recorded_argv(&sway, "argv-rec").len() == 1), "{:?}", d.log());
    assert_eq!(recorded_argv(&sway, "argv-rec")[0], ["fixed", "c"]);
    assert!(d.wait_for("launcher closed (activated)", DELAY), "{:?}", d.log());
    // Typed: the filter keeps the choice whole, spaces included.
    tools_open_and_type(&sway, &d, 2, &["-k", "Return", "-s", "200", "a b", "-k", "Return"]);
    assert!(wait_until(|| recorded_argv(&sway, "argv-rec").len() == 2), "{:?}", d.log());
    assert_eq!(recorded_argv(&sway, "argv-rec")[1], ["fixed", "a b"]);
    assert!(d.wait_for_count("launcher closed (activated)", 2, DELAY), "{:?}", d.log());
    tools_open_and_type(&sway, &d, 3, &["-k", "Return", "-s", "200", "q", "-k", "Return"]);
    assert!(wait_until(|| recorded_argv(&sway, "argv-rec").len() == 3), "{:?}", d.log());
    assert_eq!(recorded_argv(&sway, "argv-rec")[2], ["fixed", "it's \"q\""], "quotes survive: one argument");
    assert!(
        d.log().iter().all(|l| !l.contains("it's") && !l.contains("a b") && !l.contains("fixed")),
        "never a choice in the log: {:?}",
        d.log()
    );
}

/// A `confirm` entry: a second Enter inside 0.4 s of the question does nothing, one between 0.4 s
/// and 3 s runs it once, one after 3 s only asks again.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn tools_confirm_needs_a_second_enter_after_0_4_s() {
    let (sway, _hypr) = compositor("tools-confirm", 1);
    fake_recorder(&sway, "fake-danger");
    let toml = format!(
        "[tools]\nbuiltins = false\n[[tools.entry]]\nname = \"Danger\"\nrun = [\"{}\"]\nconfirm = true\n",
        sway.runtime.join("bin/fake-danger").display()
    );
    let mut d = start_daemon_with(&sway, &DaemonOptions { launcher_toml: Some(&toml), ..DaemonOptions::default() });
    ready(&d);
    // Inside 0.4 s: asked, not run.
    tools_open_and_type(&sway, &d, 1, &["-k", "Return", "-s", "50", "-k", "Return"]);
    thread::sleep(Duration::from_millis(700));
    assert!(recorded(&sway, "fake-danger").is_empty(), "a double press never confirms: {:?}", d.log());
    // wtype's keyboard goes with its process: the box closes on the lost focus.
    assert!(d.wait_for("launcher closed (focus lost)", DELAY), "{:?}", d.log());
    // After 0.6 s: runs, once.
    tools_open_and_type(&sway, &d, 2, &["-k", "Return", "-s", "600", "-k", "Return"]);
    assert!(wait_until(|| recorded(&sway, "fake-danger").len() == 1), "{:?}", d.log());
    assert!(d.wait_for("launcher closed (activated)", DELAY), "{:?}", d.log());
    // After 3.5 s the question is gone: the second Enter asks again, runs nothing.
    tools_open_and_type(&sway, &d, 3, &["-k", "Return", "-s", "3500", "-k", "Return"]);
    thread::sleep(Duration::from_millis(700));
    assert_eq!(recorded(&sway, "fake-danger").len(), 1, "still once: {:?}", d.log());
    assert_eq!(d.exit(Duration::from_millis(100)), None, "the bar keeps running");
}

/// States read at open: one on, one off, one hung (killed at 1 s, unknown); the summary line has
/// the counts, the position line the entry's place, and no line holds a name.
#[test]
#[ignore = "headless sway (nix develop)"]
fn tools_states_are_read_and_a_hung_one_killed() {
    let (sway, _hypr) = compositor("tools-states", 1);
    let on = tools_script(&sway, "fake-on", "exit 0");
    let off = tools_script(&sway, "fake-off", "exit 1");
    wait_until_executable(&on);
    let pid_file = sway.runtime.join("hung.pid");
    let hung = tools_script(&sway, "fake-hung", &format!("sleep 300 &\necho $! > '{}'\nwait", pid_file.display()));
    let entry = |n: &str, state: &Path| format!("[[tools.entry]]\nname = \"{n}\"\nrun = [\"x\"]\nstate = [\"{}\"]\n", state.display());
    let toml = format!(
        "[tools]\nbuiltins = false\n{}{}{}",
        entry("Zulu-secret-name", &on),
        entry("Yankee-secret-name", &off),
        entry("Xray-secret-name", &hung)
    );
    let d = start_daemon_with(&sway, &DaemonOptions { launcher_toml: Some(&toml), ..DaemonOptions::default() });
    ready(&d);
    assert_eq!(launcher(&sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for("tools: entry 3: state timed out after 1 s", DELAY), "{:?}", d.log());
    assert!(d.wait_for("tools: states read (1 on, 1 off, 1 unknown)", DELAY), "{:?}", d.log());
    wait_for_file(&pid_file, DELAY);
    let pid: i32 = std::fs::read_to_string(&pid_file).unwrap().trim().parse().unwrap();
    let t = Instant::now();
    while process_alive(pid) {
        assert!(t.elapsed() < Duration::from_millis(1500), "the hung state command {pid} survived its timeout");
        thread::sleep(Duration::from_millis(20));
    }
    assert!(d.log().iter().all(|l| !l.contains("secret-name")), "no entry name in the log: {:?}", d.log());
}

/// `choices_cmd`: run at each drill-in (a counter file), its lines filtered by typing, the chosen
/// line passed whole.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn tools_choices_cmd_filters_and_runs() {
    let (sway, _hypr) = compositor("tools-choices-cmd", 1);
    let rec = fake_argv_recorder(&sway, "argv-rec");
    let counter = sway.runtime.join("choices-runs");
    let lister =
        tools_script(&sway, "fake-choices", &format!("echo x >> '{}'\nprintf '%s\\n' 'one' 'two three' 'four'", counter.display()));
    let toml = format!(
        "[tools]\nbuiltins = false\n[[tools.entry]]\nname = \"Pick\"\nrun = [\"{}\", \"pick\", \"{{choice}}\"]\nchoices_cmd = [\"{}\"]\n",
        rec.display(),
        lister.display()
    );
    let d = start_daemon_with(&sway, &DaemonOptions { launcher_toml: Some(&toml), ..DaemonOptions::default() });
    ready(&d);
    let runs = || std::fs::read_to_string(&counter).unwrap_or_default().lines().count();
    tools_open_and_type(&sway, &d, 1, &["-k", "Return", "-s", "800", "three", "-k", "Return"]);
    assert!(wait_until(|| recorded_argv(&sway, "argv-rec").len() == 1), "{:?}", d.log());
    assert_eq!(recorded_argv(&sway, "argv-rec")[0], ["pick", "two three"]);
    assert_eq!(runs(), 1);
    assert!(d.wait_for("launcher closed (activated)", DELAY), "{:?}", d.log());
    tools_open_and_type(&sway, &d, 2, &["-k", "Return", "-s", "800", "-k", "Escape"]);
    assert!(wait_until(|| runs() == 2), "the command runs at each drill-in: {:?}", d.log());
    assert!(d.log().iter().all(|l| !l.contains("two three")), "never a line in the log: {:?}", d.log());
}

/// The PIDs the fake setter wrote (its own processes: the only ones this test reads).
fn setter_pids(sway: &Sway) -> Vec<i32> {
    std::fs::read_to_string(sway.runtime.join("setter-pids")).unwrap_or_default().lines().filter_map(|l| l.parse().ok()).collect()
}

/// The Wallpaper tool: `/wall` finds it, Enter opens the folder's names, `b` and Enter start the
/// setter with the file as one argument after the box closed; the name never reaches the log.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn tools_wallpaper_picks_and_starts_the_setter() {
    let (sway, _hypr) = compositor("tools-wallpaper", 1);
    let toml = wallpaper_setup(&sway);
    let mut d = start_daemon_with(&sway, &DaemonOptions { launcher_toml: Some(&toml), ..DaemonOptions::default() });
    ready(&d);
    tools_open_and_type(&sway, &d, 1, &["/wall", "-k", "Return", "-s", "800", "b", "-k", "Return"]);
    assert!(wait_until(|| setter_starts(&sway).len() == 1), "{:?}", d.log());
    let file = sway.runtime.join("walls/b.png").display().to_string();
    assert_eq!(setter_starts(&sway)[0], ["-i", file.as_str()]);
    assert!(d.wait_for("tools: built-in wallpaper.pick", DELAY), "{:?}", d.log());
    assert!(d.wait_for("wallpaper: applied", DELAY), "{:?}", d.log());
    assert!(d.log().iter().all(|l| !l.contains("b.png") && !l.contains("walls")), "never a name or the folder: {:?}", d.log());
    let pid = setter_pids(&sway)[0];
    assert!(process_alive(pid), "the setter runs on");
    // It dies with the daemon (its PDEATHSIG is the event loop's thread's).
    assert!(d.exit(Duration::from_millis(100)).is_none());
    drop(d);
    assert!(wait_until(|| !process_alive(pid)), "the setter outlived the daemon");
}

/// A second pick starts the new setter, then ends the old one: one fake setter left running.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn tools_wallpaper_replaces_the_setter() {
    let (sway, _hypr) = compositor("tools-wallpaper-again", 1);
    let toml = wallpaper_setup(&sway);
    let d = start_daemon_with(&sway, &DaemonOptions { launcher_toml: Some(&toml), ..DaemonOptions::default() });
    ready(&d);
    tools_open_and_type(&sway, &d, 1, &["/wall", "-k", "Return", "-s", "800", "a", "-k", "Return"]);
    assert!(wait_until(|| setter_pids(&sway).len() == 1), "{:?}", d.log());
    assert!(d.wait_for("launcher closed (activated)", DELAY), "{:?}", d.log());
    tools_open_and_type(&sway, &d, 2, &["/wall", "-k", "Return", "-s", "800", "b", "-k", "Return"]);
    assert!(wait_until(|| setter_pids(&sway).len() == 2), "{:?}", d.log());
    let pids = setter_pids(&sway);
    assert!(wait_until(|| !process_alive(pids[0])), "the old setter is ended once the new one runs: {:?}", d.log());
    assert!(process_alive(pids[1]), "the new one runs");
    assert_eq!(pids.iter().filter(|&&p| process_alive(p)).count(), 1);
    let file = sway.runtime.join("walls/b.png").display().to_string();
    assert_eq!(setter_starts(&sway)[1], ["-i", file.as_str()]);
}

/// `wallpaper_setup`'s launcher.toml with `then` set to a fake recorder (`fake-then`, never matugen),
/// and `name` remembered in the harness's own state directory.
fn wallpaper_with_then(sway: &Sway, remembered: Option<&str>) -> String {
    let toml = wallpaper_setup(sway);
    fake_argv_recorder(sway, "fake-then");
    if let Some(name) = remembered {
        alpheus_daemon::state_file::save_wallpaper(&sway.runtime.join("state/alpheus"), name).unwrap();
    }
    format!("{toml}then = [\"fake-then\", \"{{file}}\"]\n")
}

/// `alpheus-launch --wallpaper next`, against this test's socket only.
fn wallpaper_next(sway: &Sway) -> i32 {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let args = [OsString::from("--wallpaper"), OsString::from("next")];
    run(&args, &socket_path(&sway.runtime), &mut std::io::empty(), &mut out, &mut err)
}

/// At start the remembered wallpaper is applied again, once the loop exists; `then` does not run
/// (the colour files are already written).
#[test]
#[ignore = "headless sway (nix develop)"]
fn wallpaper_reapplied_at_start() {
    let (sway, _hypr) = compositor("wallpaper-start", 1);
    let toml = wallpaper_with_then(&sway, Some("b.png"));
    let d = start_daemon_with(&sway, &DaemonOptions { launcher_toml: Some(&toml), ..DaemonOptions::default() });
    ready(&d);
    assert!(wait_until(|| setter_starts(&sway).len() == 1), "{:?}", d.log());
    let file = sway.runtime.join("walls/b.png").display().to_string();
    assert_eq!(setter_starts(&sway)[0], ["-i", file.as_str()]);
    assert!(d.wait_for("wallpaper: applied", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_millis(300));
    assert!(recorded_argv(&sway, "fake-then").is_empty(), "then ran at start: {:?}", d.log());
    assert_eq!(setter_starts(&sway).len(), 1, "applied once");
    assert!(d.log().iter().all(|l| !l.contains("b.png") && !l.contains("walls")), "never a name or the folder: {:?}", d.log());
}

/// `--wallpaper next` twice steps through the folder (nothing remembered: the first, then the
/// second), each set followed by `then` with the file; the old setter goes once the new one runs.
#[test]
#[ignore = "headless sway (nix develop)"]
fn wallpaper_next_steps_through_the_folder() {
    let (sway, _hypr) = compositor("wallpaper-next", 1);
    let toml = wallpaper_with_then(&sway, None);
    let d = start_daemon_with(&sway, &DaemonOptions { launcher_toml: Some(&toml), ..DaemonOptions::default() });
    ready(&d);
    assert_eq!(wallpaper_next(&sway), EXIT_OK, "{:?}", d.log());
    assert!(wait_until(|| setter_starts(&sway).len() == 1), "{:?}", d.log());
    assert_eq!(wallpaper_next(&sway), EXIT_OK, "{:?}", d.log());
    assert!(wait_until(|| setter_starts(&sway).len() == 2), "{:?}", d.log());
    let (a, b) = (sway.runtime.join("walls/a.png").display().to_string(), sway.runtime.join("walls/b.png").display().to_string());
    assert_eq!(setter_starts(&sway), [vec!["-i".to_string(), a.clone()], vec!["-i".to_string(), b.clone()]]);
    assert!(wait_until(|| recorded_argv(&sway, "fake-then").len() == 2), "then after each set: {:?}", d.log());
    assert_eq!(recorded_argv(&sway, "fake-then"), [vec![a], vec![b]]);
    let pids = setter_pids(&sway);
    assert!(wait_until(|| !process_alive(pids[0])), "the old setter is ended: {:?}", d.log());
    assert!(process_alive(pids[1]));
}

/// `remember = false`: `--wallpaper next` still steps (`a.png`, then `b.png`) from the name the
/// daemon last applied, held in its memory; no state file is written.
#[test]
#[ignore = "headless sway (nix develop)"]
fn wallpaper_next_steps_without_remember() {
    let (sway, _hypr) = compositor("wallpaper-next-forget", 1);
    let toml = format!("{}remember = false\n", wallpaper_setup(&sway));
    let d = start_daemon_with(&sway, &DaemonOptions { launcher_toml: Some(&toml), ..DaemonOptions::default() });
    ready(&d);
    assert_eq!(wallpaper_next(&sway), EXIT_OK, "{:?}", d.log());
    assert!(wait_until(|| setter_starts(&sway).len() == 1), "{:?}", d.log());
    assert_eq!(wallpaper_next(&sway), EXIT_OK, "{:?}", d.log());
    assert!(wait_until(|| setter_starts(&sway).len() == 2), "{:?}", d.log());
    let (a, b) = (sway.runtime.join("walls/a.png").display().to_string(), sway.runtime.join("walls/b.png").display().to_string());
    assert_eq!(setter_starts(&sway), [vec!["-i".to_string(), a], vec!["-i".to_string(), b]]);
    assert!(!sway.runtime.join("state/alpheus/wallpaper").exists(), "nothing remembered on disk");
}

/// The setter applied at start is the daemon's child: when the harness stops the daemon, no fake
/// setter of this test is left running.
#[test]
#[ignore = "headless sway (nix develop)"]
fn wallpaper_setter_dies_with_the_daemon() {
    let (sway, _hypr) = compositor("wallpaper-dies", 1);
    let toml = wallpaper_with_then(&sway, Some("a.png"));
    let mut d = start_daemon_with(&sway, &DaemonOptions { launcher_toml: Some(&toml), ..DaemonOptions::default() });
    ready(&d);
    assert!(wait_until(|| setter_pids(&sway).len() == 1), "{:?}", d.log());
    let pid = setter_pids(&sway)[0];
    assert!(process_alive(pid), "the setter runs");
    assert!(d.exit(Duration::from_millis(100)).is_none());
    drop(d);
    assert!(wait_until(|| setter_pids(&sway).iter().all(|&p| !process_alive(p))), "a setter outlived the daemon");
}

/// Enter held on an entry with choices drills once: the repeats do nothing (they would otherwise run
/// its first choice), so a key held past a box never acts in what it opened.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn tools_a_held_enter_drills_once_and_runs_nothing() {
    let (sway, _hypr) = compositor("tools-held", 1);
    fake_recorder(&sway, "fake-plain");
    let toml = format!(
        "[tools]\nbuiltins = false\n[[tools.category]]\nname = \"Fake\"\n[[tools.entry]]\nname = \"Plain\"\ncategory = \"Fake\"\nrun = [\"{}\", \"{{choice}}\"]\n\
         choices = [\"one\"]\n",
        sway.runtime.join("bin/fake-plain").display()
    );
    let d = start_daemon_with(&sway, &DaemonOptions { launcher_toml: Some(&toml), ..DaemonOptions::default() });
    ready(&d);
    tools_open_and_type(&sway, &d, 1, &["-P", "Return", "-s", "1500", "-p", "Return"]);
    thread::sleep(Duration::from_millis(500));
    assert!(recorded(&sway, "fake-plain").is_empty(), "a held Enter ran the entry: {:?}", d.log());
    assert_eq!(d.count("launcher closed (activated)"), 0, "{:?}", d.log());
}

/// The Wi-Fi built-in opens the quick panel on the Wi-Fi detail, and the Enter still held when the
/// panel opens does not act in it (no connect, no log).
#[test]
#[ignore = "headless sway, grim, dbus-daemon and wtype (nix develop)"]
fn tools_wifi_builtin_opens_the_quick_detail_and_the_repeat_stays_out() {
    let (_bus, nm, sway, _hypr, d) = wifi_daemon("tools-wifi");
    assert_eq!(launcher(&sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for(SHOWN, DELAY), "{:?}", d.log());
    // `/` starts the search (`w` is Wi-Fi's letter at the Tools root), `wifi` finds the one row;
    // Return held 1.2 s: the press runs it, the repeats (after 600 ms) come after the panel took the
    // keyboard.
    let held = wtype_spawn(&sway, &["-s", "300", "/wifi", "-s", "200", "-P", "Return", "-s", "1200", "-p", "Return"]);
    assert!(d.wait_for("tools: built-in quick.wifi", DELAY), "{:?}", d.log());
    assert!(d.wait_for("quick shown", DELAY), "{:?}", d.log());
    assert!(wait_for_call(&sway, "nmcli", "nmcli device wifi rescan"), "{:?} {:?}", recorded(&sway, "nmcli"), d.log());
    assert!(wait_for_the_detail(&nm), "{:?}", nm.calls());
    held.wait().unwrap();
    thread::sleep(Duration::from_millis(500));
    assert!(
        recorded(&sway, "nmcli").iter().all(|c| !c.contains("connection up") && !c.contains("connect ")),
        "the held Enter acted in the panel: {:?}",
        recorded(&sway, "nmcli")
    );
    assert_eq!(d.count("quick: wifi connect"), 0, "{:?}", d.log());
    keys(&sway, &["Escape", "Escape"]);
    assert!(d.wait_for("popup closed (escape)", DELAY), "{:?}", d.log());
}

/// The Clipboard built-in opens the history (its Enter copies the newest back); with the history
/// off the row is absent (typing `clip` and Enter runs nothing).
#[test]
#[ignore = "headless sway, wtype and wl-clipboard (nix develop)"]
fn tools_clipboard_builtin_opens_the_history() {
    let (sway, d) = clip_daemon("tools-clip", Some(CLIP_ON));
    drop(clip_copy(&sway, "alpha", false));
    thread::sleep(Duration::from_millis(300));
    assert_eq!(launcher(&sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for_count(SHOWN, 1, DELAY), "{:?}", d.log());
    // `/` starts the search: `c` is the Clipboard's letter at the Tools root.
    assert!(wtype(&sway, &["-s", "300", "/clip", "-k", "Return"]).success());
    assert!(d.wait_for("tools: built-in clipboard", DELAY), "{:?}", d.log());
    assert!(d.wait_for_count(SHOWN, 2, DELAY), "the history box shown: {:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "-k", "Return"]).success());
    assert!(d.wait_for_count("launcher closed (activated)", 2, DELAY), "{:?}", d.log());
    assert_eq!(wl_paste(&sway).as_deref(), Some("alpha"), "the history row's Enter copied it back: {:?}", d.log());
    // Off: no row, so nothing runs.
    let (sway, d) = clip_daemon("tools-clip-off", None);
    assert_eq!(launcher(&sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for_count(SHOWN, 1, DELAY), "{:?}", d.log());
    // The whole word: "clip" is a subsequence of the Displays entry's description ("Open the
    // control center's Displays tab"), which now runs (the managed window) instead of staying put.
    assert!(wtype(&sway, &["-s", "300", "/clipboard", "-k", "Return"]).success());
    thread::sleep(Duration::from_millis(500));
    assert_eq!(d.count("tools: built-in"), 0, "{:?}", d.log());
    assert_eq!(d.count("launcher closed (activated)"), 0, "{:?}", d.log());
}

/// The Emoji built-in reopens Mod+Space with `:` typed: an apps open (the scan runs), the emoji rows
/// shown, and Enter on one copies it through `copy` (a stub, never `wl-copy`).
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn tools_emoji_builtin_opens_the_picker() {
    use std::os::unix::fs::PermissionsExt;
    let (sway, _hypr) = compositor("tools-emoji", 1);
    let copied = sway.runtime.join("copied");
    let stub = sway.runtime.join("fake-copy");
    std::fs::write(&stub, format!("#!/bin/sh\ncat > '{0}.tmp' && mv '{0}.tmp' '{0}'\n", copied.display())).unwrap();
    std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).unwrap();
    let toml = format!("copy = [\"{}\"]\n", stub.display());
    let d = start_daemon_with(&sway, &DaemonOptions { launcher_toml: Some(&toml), ..DaemonOptions::default() });
    ready(&d);
    assert_eq!(launcher(&sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for_count(SHOWN, 1, DELAY), "{:?}", d.log());
    assert_eq!(d.count(SCAN_STARTED), 0, "the Tools box scans nothing: {:?}", d.log());
    assert!(wtype(&sway, &["-s", "300", "emoji", "-k", "Return"]).success());
    assert!(d.wait_for("tools: built-in emoji", DELAY), "{:?}", d.log());
    assert!(d.wait_for_count(SHOWN, 2, DELAY), "the picker shown: {:?}", d.log());
    assert!(d.wait_for(SCAN_STARTED, DELAY), "a full apps open, so erasing `:` shows the apps: {:?}", d.log());
    // `:` is typed for the user: a name alone finds an emoji row, and Enter copies that emoji.
    assert!(wtype(&sway, &["-s", "300", "abacus", "-k", "Return"]).success());
    wait_for_file(&copied, DELAY);
    assert_eq!(std::fs::read_to_string(&copied).unwrap(), "\u{1F9EE}", "the emoji row's Enter copied the abacus: {:?}", d.log());
    assert!(d.wait_for("launcher closed (activated)", DELAY), "{:?}", d.log());
}

/// `/` in Mod+Space jumps into the Tools menu (its states are read); Backspace returns to All with
/// the apps the scan delivered, and a slow source's entries, still there.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn tools_slash_prefix_keeps_the_apps() {
    let (sway, _hypr) = compositor("tools-slash", 1);
    fake_program(&sway, "fake-notes");
    let on = tools_script(&sway, "fake-on", "exit 0");
    wait_until_executable(&on);
    let entry = desktop("Fakenotes", "fake-notes");
    let files = [("alpheus-fake-notes.desktop", entry.as_str())];
    let rec = fake_argv_recorder(&sway, "argv-rec");
    let slow = tools_script(&sway, "fake-slow-list", "sleep 0.5\necho 'Zulu line'");
    let toml = format!(
        "[[tools.entry]]\nname = \"Zed\"\nrun = [\"x\"]\nstate = [\"{}\"]\n[[sources]]\nname = \"Slow\"\nlist = [\"{}\"]\nrun = [\"{}\", \"{{line}}\"]\n",
        on.display(),
        slow.display(),
        rec.display()
    );
    let d = start_daemon_with(&sway, &DaemonOptions { launcher_toml: Some(&toml), desktop_files: &files, ..DaemonOptions::default() });
    ready(&d);
    assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
    assert!(d.wait_for(SHOWN, DELAY), "{:?}", d.log());
    assert!(d.wait_for(SCAN_STARTED, DELAY), "{:?}", d.log());
    assert_eq!(d.count("tools: states read"), 0, "a plain Mod+Space open reads no state: {:?}", d.log());
    // `/` (the Tools mode: its states line), a wait for the scan, Backspace (All), the app's name.
    assert!(wtype(&sway, &["-s", "800", "/", "-s", "300", "-k", "BackSpace", "-s", "200", "fakeno", "-k", "Return"]).success());
    assert!(d.wait_for("tools: states read (1 on, 0 off, 0 unknown)", DELAY), "the jump reads the states: {:?}", d.log());
    wait_for_file(&sway.runtime.join("launched-fake-notes"), DELAY);
    assert!(d.wait_for("launcher closed (activated)", DELAY), "{:?}", d.log());
    // The same for the second delivery, slower than the jump: the source's entries arrive while the
    // Tools mode shows, and are there when Backspace goes back.
    assert_eq!(launcher(&sway, &Request::Toggle), Reply::Done);
    assert!(d.wait_for_count(SHOWN, 2, DELAY), "{:?}", d.log());
    assert!(wtype(&sway, &["-s", "100", "/", "-s", "2000", "-k", "BackSpace", "-s", "200", "zulu", "-k", "Return"]).success());
    assert!(wait_until(|| recorded_argv(&sway, "argv-rec").len() == 1), "the slow source's entry was lost: {:?}", d.log());
    // The phase still bites: the entries were delivered after the jump into Tools (the second
    // states line is the jump's), not before it.
    let log = d.log();
    let at = |what: &str, nth: usize| log.iter().enumerate().filter(|(_, l)| l.contains(what)).nth(nth).map(|(i, _)| i);
    let (jump, delivered) = (at("tools: states read", 1), at("ms after the request", 1));
    assert!(jump.is_some() && delivered.is_some() && jump < delivered, "the source delivered before the jump: {log:?}");
    assert_eq!(recorded_argv(&sway, "argv-rec")[0], ["Zulu line"]);
}

/// The Tab built-in runs a set `[actions] open_tab` with `{tab}` (its program missing: nothing starts);
/// left empty, the managed window's terminal runs `alpheus --managed <token> --tab <slug>`.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn tools_tab_builtin_runs_open_tab_or_falls_back() {
    let (sway, _hypr) = compositor("tools-tab", 1);
    let open = fake_recorder(&sway, "fake-open");
    let bar = format!("[actions]\nopen_tab = [\"{}\", \"{{tab}}\"]\n", open.display());
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(&bar), ..DaemonOptions::default() });
    ready(&d);
    tools_open_and_type(&sway, &d, 1, &["Displays", "-k", "Return"]);
    assert!(wait_for_call(&sway, "fake-open", "fake-open displays"), "{:?} {:?}", recorded(&sway, "fake-open"), d.log());
    assert!(d.wait_for("tools: built-in tab.displays", DELAY), "{:?}", d.log());
    drop(d);
    // Left empty (the default), a tab asks the managed window: the launcher's terminal gets
    // `alpheus --managed <token> --tab displays`.
    let (sway, _hypr) = compositor("tools-tab-managed", 1);
    let term = fake_argv_recorder(&sway, "term-rec");
    let toml = format!("terminal = [\"{}\", \"-e\"]\n", term.display());
    let d = start_daemon_with(&sway, &DaemonOptions { launcher_toml: Some(&toml), ..DaemonOptions::default() });
    ready(&d);
    tools_open_and_type(&sway, &d, 1, &["Displays", "-k", "Return"]);
    assert!(wait_until(|| recorded_argv(&sway, "term-rec").len() == 1), "{:?}", d.log());
    let argv = &recorded_argv(&sway, "term-rec")[0];
    let words: Vec<&str> = argv.iter().map(String::as_str).collect();
    assert_eq!((&words[..3], &words[4..]), (&["-e", "alpheus", "--managed"][..], &["--tab", "displays"][..]), "{argv:?}");
    drop(d);
    // A set open_tab whose program is missing says so and starts nothing, in the terminal either.
    let (sway, _hypr) = compositor("tools-tab-missing", 1);
    let term = fake_argv_recorder(&sway, "term-rec");
    let bar = "[actions]\nopen_tab = [\"no-such-program-xyz\", \"{tab}\"]\n";
    let toml = format!("terminal = [\"{}\", \"-e\"]\n", term.display());
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(bar), launcher_toml: Some(&toml), ..DaemonOptions::default() });
    ready(&d);
    tools_open_and_type(&sway, &d, 1, &["Displays", "-k", "Return"]);
    assert!(!wait_until(|| !recorded_argv(&sway, "term-rec").is_empty()), "nothing started: {:?}", recorded_argv(&sway, "term-rec"));
}

/// A Diagnostics preset built-in asks the managed window (the terminal runs `alpheus --managed <token>
/// --tab diagnostics --preset <slug>`), and "USB events" the fixed script
/// in `terminal_hold`; both through recorders, and the log names the built-in by id only.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn a_diag_preset_entry_opens_the_tab_on_it() {
    let (sway, _hypr) = compositor("tools-diag-presets", 1);
    let term = fake_argv_recorder(&sway, "term-rec");
    let hold = fake_argv_recorder(&sway, "hold-rec");
    let toml = format!("terminal = [\"{}\", \"-e\"]\nterminal_hold = [\"{}\", \"--hold\"]\n", term.display(), hold.display());
    let d = start_daemon_with(&sway, &DaemonOptions { launcher_toml: Some(&toml), ..DaemonOptions::default() });
    ready(&d);
    tools_open_and_type(&sway, &d, 1, &["Out of memory", "-k", "Return"]);
    assert!(wait_until(|| recorded_argv(&sway, "term-rec").len() == 1), "{:?}", d.log());
    let argv = &recorded_argv(&sway, "term-rec")[0];
    let words: Vec<&str> = argv.iter().map(String::as_str).collect();
    assert_eq!(
        (&words[..3], &words[4..]),
        (&["-e", "alpheus", "--managed"][..], &["--tab", "diagnostics", "--preset", "oom"][..]),
        "{argv:?}"
    );
    assert!(d.wait_for("tools: built-in diag.preset.oom", DELAY), "{:?}", d.log());
    assert!(d.wait_for("launcher closed (activated)", DELAY), "{:?}", d.log());
    tools_open_and_type(&sway, &d, 2, &["USB events", "-k", "Return"]);
    assert!(wait_until(|| recorded_argv(&sway, "hold-rec").len() == 1), "{:?}", d.log());
    let argv = &recorded_argv(&sway, "hold-rec")[0];
    assert_eq!(&argv[..3], ["--hold", "sh", "-c"]);
    assert!(argv[3].contains("udevadm monitor --udev --subsystem-match=usb"), "{argv:?}");
    assert!(d.wait_for("tools: built-in diag.usb_events", DELAY), "{:?}", d.log());
    assert!(d.log().iter().all(|l| !l.contains("udevadm") && !l.contains("--preset")), "never the command: {:?}", d.log());
}

/// The Shield built-in opens the quick panel on the Shield detail when `[shield]` is configured
/// and the `quick` module is on; without `[shield]` the row is absent (typing `Shield` and Enter
/// runs nothing).
#[test]
#[ignore = "headless sway, dbus-daemon and wtype (nix develop)"]
fn tools_shield_builtin_opens_the_detail_when_configured() {
    let w = shield_daemon("tools-shield", &ShieldSetup::default());
    tools_open_and_type(&w.sway, &w.d, 1, &["Shield", "-k", "Return"]);
    assert!(w.d.wait_for("tools: built-in quick.shield", DELAY), "{:?}", w.d.log());
    assert!(w.d.wait_for("quick shown", DELAY), "the panel opens on the Shield: {:?}", w.d.log());
    assert_eq!(w.d.count("tools: the shield is not built in"), 0, "{:?}", w.d.log());
    drop(w);
    let w = shield_daemon("tools-shield-off", &ShieldSetup { configured: false, ..ShieldSetup::default() });
    tools_open_and_type(&w.sway, &w.d, 1, &["Shield", "-k", "Return"]);
    thread::sleep(Duration::from_millis(600));
    assert_eq!(w.d.count("tools: built-in quick.shield"), 0, "no row without [shield]: {:?}", w.d.log());
    assert_eq!(w.d.count("quick shown"), 0, "{:?}", w.d.log());
}

/// The Diagnostics built-in is listed and opens the control center on its tab (`--tab diagnostics`).
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn tools_diagnostics_builtin_opens_its_tab() {
    let (sway, _hypr) = compositor("tools-diag", 1);
    let open = fake_recorder(&sway, "fake-open");
    let bar = format!("[actions]\nopen_tab = [\"{}\", \"{{tab}}\"]\n", open.display());
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(&bar), ..DaemonOptions::default() });
    ready(&d);
    tools_open_and_type(&sway, &d, 1, &["Diagnostics", "-k", "Return"]);
    assert!(wait_for_call(&sway, "fake-open", "fake-open diagnostics"), "{:?} {:?}", recorded(&sway, "fake-open"), d.log());
    assert!(d.wait_for("tools: built-in tab.diagnostics", DELAY), "{:?}", d.log());
}

/// Nothing at rest after a cycle that read states, asked a question (closed with it pending, and
/// left to expire): no loop wake-up in 5 s each, the thread count where it was.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn tools_at_rest_no_wakeups_after_a_cycle() {
    let (sway, _hypr) = compositor("tools-rest", 1);
    fake_recorder(&sway, "fake-danger");
    let on = tools_script(&sway, "fake-on", "exit 0");
    wait_until_executable(&on);
    let toml = format!(
        "[tools]\nbuiltins = false\n[[tools.category]]\nname = \"Fake\"\n[[tools.entry]]\nname = \"Danger\"\ncategory = \"Fake\"\n\
         run = [\"{}\"]\nconfirm = true\nstate = [\"{}\"]\n",
        sway.runtime.join("bin/fake-danger").display(),
        on.display()
    );
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(CLOCK_BAR), launcher_toml: Some(&toml), ..DaemonOptions::default() });
    ready(&d);
    thread::sleep(Duration::from_millis(500));
    let threads = d.threads();
    // A question asked (Enter on the entry, the panel's first tool), the box then closed by the verb
    // with the question still pending (inside its 3 s; Escape would cancel it first). wtype keeps
    // its keyboard up meanwhile, so nothing but the verb closes the box.
    assert_eq!(launcher(&sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for_count(SHOWN, 1, DELAY), "{:?}", d.log());
    let held = wtype_spawn(&sway, &["-s", "300", "-k", "Return", "-s", "20000"]);
    assert!(d.wait_for("tools: states read (1 on, 0 off, 0 unknown)", DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_millis(1200)); // asked at ~0.3 s, expires at ~3.3 s
    assert_eq!(launcher(&sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for("launcher closed (toggle)", DELAY), "{:?}", d.log());
    drop(held);
    assert_eq!(recorded(&sway, "fake-danger").len(), 0, "only ever asked: {:?}", d.log());
    thread::sleep(Duration::from_millis(1500));
    away_from_the_minute();
    assert_at_rest(&d, "at rest after a question closed with the box");
    // A question left to expire (3.5 s), then the box closed.
    tools_open_and_type(&sway, &d, 2, &["-k", "Return", "-s", "100", "-k", "Return", "-s", "3500", "-k", "Escape"]);
    assert!(d.wait_for_count("launcher closed (escape)", 1, DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_millis(1500));
    away_from_the_minute();
    assert_at_rest(&d, "at rest after an expired question");
    // The box left open after a question expired: no timer keeps ticking (wtype's keyboard stays up).
    // Started early in the minute and held 25 s, so the hold outlives the window whatever
    // `away_from_the_minute` waits for (no step of the keyboard's leaving inside it).
    while !(2..=20).contains(&alpheus_daemon::clock::LocalTime::now().0.second) {
        thread::sleep(Duration::from_millis(200));
    }
    assert_eq!(launcher(&sway, &Request::Tools), Reply::Done);
    assert!(d.wait_for_count(SHOWN, 3, DELAY), "{:?}", d.log());
    let held = wtype_spawn(&sway, &["-s", "300", "-k", "Return", "-s", "100", "-k", "Return", "-s", "25000"]);
    thread::sleep(Duration::from_millis(4000)); // asked at 0.4 s, expired at 3.4 s, redrawn
    assert_at_rest(&d, "with the box open after the question expired");
    drop(held);
    assert_eq!(d.threads(), threads, "no thread left behind");
}
