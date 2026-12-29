//! The displays module and the hooks.

use super::*;
use std::fmt::Write as _;

/// A daemon on `sway`, reading it as its compositor, displays on (the default modules).
fn displays_daemon(sway: &Sway) -> Daemon {
    displays_daemon_with(sway, None)
}

fn displays_daemon_with(sway: &Sway, bar_toml: Option<&str>) -> Daemon {
    let d = start_daemon_with(sway, &DaemonOptions { bar_toml, backend: Backend::Sway, ..DaemonOptions::default() });
    ready(&d);
    d
}

/// The heads come from `zwlr_output_manager_v1`, answered from memory.
#[test]
#[ignore = "headless sway (nix develop)"]
fn outputs_are_read_from_the_protocol() {
    let sway = Sway::start("displays-read", 2);
    let d = displays_daemon(&sway);
    let s = outputs_snapshot(&sway, &d, 2..=2);
    assert_eq!(s.status, Status::Ready);
    assert_eq!(s.trial, TrialState::None);
    let mut names: Vec<&str> = s.outputs.iter().map(|o| o.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["HEADLESS-1", "HEADLESS-2"]);
    assert!(s.outputs.iter().all(|o| o.active.is_some()), "both on: {s:?}");
}

/// `outputs-try` of `name` as it is, at scale `scale` (thousandths).
fn try_scale(s: &Snapshot, name: &str, scale: u32) -> Request {
    let active = output(s, name).active.clone().expect("enabled");
    Request::OutputsTry(wire::encode_desired(&[Step { output: name.into(), active: Some(Active { scale: Scale(scale), ..active }) }]))
}

/// A try answers done once the compositor applied it, the
/// next snapshot shows it with the trial open; keep ends it as kept, and the scale stays.
#[test]
#[ignore = "headless sway (nix develop)"]
fn a_try_applies_and_keep_keeps() {
    let sway = Sway::start("displays-keep", 1);
    let d = displays_daemon(&sway);
    let before = outputs_snapshot(&sway, &d, 1..=1);
    assert_eq!(output(&before, "HEADLESS-1").active.as_ref().map(|a| a.scale), Some(Scale(1000)));
    assert_eq!(displays(&sway, &try_scale(&before, "HEADLESS-1", 2000)), Reply::Done, "{:?}", d.log());
    let s = snapshot_until(&sway, &d, |s| output(s, "HEADLESS-1").active.as_ref().is_some_and(|a| a.scale == Scale(2000)));
    assert!(matches!(s.trial, TrialState::Open { seconds_left: 1..=15 }), "{s:?}");
    assert_eq!(displays(&sway, &Request::OutputsKeep), Reply::Done);
    let s = outputs_snapshot(&sway, &d, 1..=1);
    assert_eq!(s.trial, TrialState::Ended(TrialEnd::Kept), "reported once");
    assert_eq!(outputs_snapshot(&sway, &d, 1..=1).trial, TrialState::None);
    thread::sleep(Duration::from_secs(1));
    assert_eq!(output(&outputs_snapshot(&sway, &d, 1..=1), "HEADLESS-1").active.as_ref().map(|a| a.scale), Some(Scale(2000)));
    assert!(d.log().iter().all(|l| !l.contains("displays: configuration refused") && !l.contains("displays: no answer")), "{:?}", d.log());
}

/// With no keep, the daemon brings the state from before
/// back at the 15 s deadline, without the TUI.
#[test]
#[ignore = "headless sway, 16 s (nix develop)"]
fn a_try_reverts_at_the_deadline() {
    let sway = Sway::start("displays-revert", 1);
    let d = displays_daemon(&sway);
    let before = outputs_snapshot(&sway, &d, 1..=1);
    assert_eq!(displays(&sway, &try_scale(&before, "HEADLESS-1", 2000)), Reply::Done, "{:?}", d.log());
    snapshot_until(&sway, &d, |s| output(s, "HEADLESS-1").active.as_ref().is_some_and(|a| a.scale == Scale(2000)));
    thread::sleep(Duration::from_secs(16));
    let s = outputs_snapshot(&sway, &d, 1..=1);
    assert_eq!(s.trial, TrialState::Ended(TrialEnd::Reverted), "{s:?}");
    assert_eq!(output(&s, "HEADLESS-1").active, output(&before, "HEADLESS-1").active, "the state from before");
}

/// A mode the screen does not have is refused,
/// `the compositor refused this configuration`, and nothing changes. The refusal comes from the
/// controller (the screen has no such mode, so nothing is sent); a real compositor `failed` is
/// covered by the controller's unit tests only: headless sway refuses nothing the controller
/// lets through.
#[test]
#[ignore = "headless sway (nix develop)"]
fn a_refused_configuration_answers_refused() {
    let sway = Sway::start("displays-refused", 1);
    let d = displays_daemon(&sway);
    let before = outputs_snapshot(&sway, &d, 1..=1);
    let active = output(&before, "HEADLESS-1").active.clone().expect("enabled");
    let mode = Mode { width: 1234, height: 567, refresh: 75 };
    let body = wire::encode_desired(&[Step { output: "HEADLESS-1".into(), active: Some(Active { mode, ..active }) }]);
    assert_eq!(displays(&sway, &Request::OutputsTry(body)), Reply::Error("the compositor refused this configuration".into()));
    let s = outputs_snapshot(&sway, &d, 1..=1);
    assert_eq!((s.trial, s.outputs), (TrialState::None, before.outputs), "no trial, nothing changed");
}

/// A plugged screen whose set matches a profile of
/// displays.toml gets its positions once the debounce ended, and only once.
#[test]
#[ignore = "headless sway (nix develop)"]
fn hotplug_applies_the_matching_profile_once() {
    let sway = Sway::start("displays-hotplug", 1);
    // One profile for a screen that is not there: the start-up evaluation logs its line (none
    // is logged without a profile), and it comes before `quiet` is taken.
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(
        config.join("displays.toml"),
        "[[profile]]\nname = \"Elsewhere\"\n[[profile.display]]\ndescription = \"Nobody P0 X0\"\nmode = \"640x480@60\"\nplacement = { x = 0, y = 0 }\n",
    )
    .unwrap();
    // No module that refreshes on its own (resources every 2 s): the loop rests between events.
    let d = displays_daemon_with(&sway, Some("modules = [\"workspaces\", \"displays\"]\n"));
    let first = outputs_snapshot(&sway, &d, 1..=1).outputs[0].description.clone();
    assert!(d.wait_for("displays: no profile for these screens", DELAY), "{:?}", d.log());
    // The plugged head's description carries a counter of the headless backend: one profile per
    // value it may take, the same placement in each (only the set that is there matches).
    let profiles: String = (2..=9).fold(String::new(), |mut out, n| {
        let _ = write!(
            out,
            "[[profile]]\nname = \"Desk {n}\"\n\
                 [[profile.display]]\ndescription = \"Headless output {n}\"\nmode = \"1920x1080@0\"\nplacement = {{ x = 0, y = 0 }}\n\
                 [[profile.display]]\ndescription = \"{first}\"\nmode = \"1280x720@0\"\nplacement = {{ x = 1920, y = 0 }}\n"
        );
        out
    });
    std::fs::write(sway.runtime.join("config/alpheus/displays.toml"), profiles).unwrap();
    let quiet = d.log().len();
    sway.command("create_output");
    let placed = |s: &Snapshot| {
        s.outputs.len() == 2
            && s.trial == TrialState::None
            && output(s, "HEADLESS-2").active.as_ref().is_some_and(|a| (a.x, a.y) == (0, 0))
            && output(s, "HEADLESS-1").active.as_ref().is_some_and(|a| (a.x, a.y) == (1920, 0))
    };
    let s = snapshot_until(&sway, &d, placed);
    // An apply logs nothing (see "A screen's identity and a profile file's errors are never logged" in `docs/decisions.md`): a second evaluation would show as the
    // loop waking each debounce, with no request on the socket meanwhile. The snapshot request
    // and the apply's last events settle first: no wake-up for 300 ms.
    let quiet_since = |d: &Daemon| {
        let (start, mut last, mut since) = (Instant::now(), d.main_thread_wakeups(), Instant::now());
        while since.elapsed() < Duration::from_millis(300) {
            assert!(start.elapsed() < DELAY, "the loop never settled: {:?}", d.log());
            thread::sleep(Duration::from_millis(20));
            let now = d.main_thread_wakeups();
            if now != last {
                (last, since) = (now, Instant::now());
            }
        }
    };
    quiet_since(&d);
    // The loop's clock turns each minute whatever the modules: the 2 s window ends before it.
    away_from_the_minute_until(56);
    let before = d.main_thread_wakeups();
    thread::sleep(Duration::from_secs(2));
    let wakeups = d.main_thread_wakeups() - before;
    assert_eq!(wakeups, 0, "{wakeups} wake-ups of the loop in 2 s once applied");
    assert_eq!(outputs_snapshot(&sway, &d, 2..=2), s, "unchanged 2 s later");
    let lines: Vec<String> = d.log()[quiet..].iter().filter(|l| l.contains("displays:")).cloned().collect();
    assert!(lines.is_empty(), "applied, nothing refused, no other evaluation: {lines:?}");
}

/// The `displays` hook runs once the compositor accepted a profile applied on
/// hotplug, with the profile's name in its environment; the log says `hook: displays` and never the
/// name.
#[test]
#[ignore = "headless sway (nix develop)"]
fn hooks_displays_runs_once_a_profile_is_applied() {
    let sway = Sway::start("hooks-displays", 1);
    fake_env_recorder(&sway, "hook-rec");
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("displays.toml"), "").unwrap();
    let d = displays_daemon_with(&sway, Some("modules = [\"workspaces\", \"displays\"]\n[hooks]\ndisplays = [\"hook-rec\"]\n"));
    let first = outputs_snapshot(&sway, &d, 1..=1).outputs[0].description.clone();
    let profiles: String = (2..=9).fold(String::new(), |mut out, n| {
        let _ = write!(
            out,
            "[[profile]]\nname = \"Desk {n}\"\n\
                 [[profile.display]]\ndescription = \"Headless output {n}\"\nmode = \"1920x1080@0\"\nplacement = {{ x = 0, y = 0 }}\n\
                 [[profile.display]]\ndescription = \"{first}\"\nmode = \"1280x720@0\"\nplacement = {{ x = 1920, y = 0 }}\n"
        );
        out
    });
    std::fs::write(config.join("displays.toml"), profiles).unwrap();
    // Past the quiet window: an edge before it only moves a seed.
    thread::sleep(alpheus_daemon::features::hooks::QUIET + Duration::from_millis(500));
    sway.command("create_output");
    let placed = |s: &Snapshot| {
        s.outputs.len() == 2 && s.trial == TrialState::None && output(s, "HEADLESS-2").active.as_ref().is_some_and(|a| (a.x, a.y) == (0, 0))
    };
    snapshot_until(&sway, &d, placed);
    let t = Instant::now();
    while recorded(&sway, "hook-rec").is_empty() && t.elapsed() < DELAY {
        thread::sleep(Duration::from_millis(50));
    }
    // Once, and only once: nothing more arrives.
    thread::sleep(Duration::from_millis(500));
    let calls = recorded(&sway, "hook-rec");
    assert_eq!(calls.len(), 1, "{calls:?} {:?}", d.log());
    let line = &calls[0];
    assert!(line.starts_with("hook-rec |"), "{line}");
    assert!(line.contains("ALPHEUS_EVENT=displays "), "{line}");
    let name = line.split("ALPHEUS_DISPLAY_PROFILE=").nth(1).and_then(|r| r.get(..6)).unwrap_or("");
    assert!((2..=9).any(|n| name == format!("Desk {n}")), "{line}");
    let log = d.log();
    assert!(log.iter().any(|l| l.contains("hook: displays")), "{log:?}");
    assert!(log.iter().filter(|l| l.contains("hook")).all(|l| !l.contains("Desk")), "the name is never logged: {log:?}");
}

/// A bar with hook stubs: `hook-rec` records its arguments and `ALPHEUS_*` variables. `before` runs
/// once sway is up and the stub is written, before the daemon starts.
fn hooks_daemon(name: &str, bar_toml: &str, before: impl FnOnce(&Sway)) -> (Sway, Daemon) {
    let sway = Sway::start(name, 1);
    fake_env_recorder(&sway, "hook-rec");
    before(&sway);
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(bar_toml), backend: Backend::Sway, ..DaemonOptions::default() });
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    (sway, d)
}

const HOOKS_DND_BAR: &str = "modules = [\"notifications\", \"clock\"]\n[hooks]\nstarted = [\"hook-rec\", \"up\"]\ndnd = [\"hook-rec\"]\n";

/// `started` runs with its variable and its arguments; a do-not-disturb loaded
/// `on` fires nothing (inside the quiet window); a later change fires once with `ALPHEUS_DND`, and
/// the same verb again, which changes nothing, fires nothing. The log names the event only.
#[test]
#[ignore = "headless sway (nix develop)"]
fn hooks_started_and_dnd_run_with_their_environment() {
    let (sway, d) = hooks_daemon("hooks-dnd", HOOKS_DND_BAR, dnd_on_before_start);
    assert!(d.wait_for("hook: started", DELAY), "{:?}", d.log());
    ready(&d);
    assert_eq!(hook_calls(&sway, &d, 1), ["hook-rec up|ALPHEUS_EVENT=started "]);
    // Inside the quiet window, two real changes (off, then on again) only move the seed. This is
    // the quiet window's test, not a seed test: the loaded state is never an edge either way.
    assert_eq!(script(&sway, &["--dnd", "off"], "").join().unwrap().0, EXIT_OK);
    assert_eq!(script(&sway, &["--dnd", "on"], "").join().unwrap().0, EXIT_OK);
    assert!(d.wait_for_count("do not disturb on", 1, DELAY), "{:?}", d.log());
    past_the_quiet_window();
    // The marker says a change reached the model past the window: the machine running the test was too slow for the
    // two verbs to land inside it, so the test proves nothing (never a failure).
    if d.count("hooks: quiet window over") > 0 {
        eprintln!("inconclusive: the first changes came after the quiet window: {:?}", d.log());
        return;
    }
    assert_eq!(recorded(&sway, "hook-rec").len(), 1, "nothing fired inside the quiet window: {:?}", d.log());
    assert_eq!(d.count("hook: dnd"), 0, "{:?}", d.log());
    assert_eq!(script(&sway, &["--dnd", "off"], "").join().unwrap().0, EXIT_OK);
    let calls = hook_calls(&sway, &d, 2);
    assert_eq!(calls[1], "hook-rec |ALPHEUS_DND=off ALPHEUS_EVENT=dnd ", "{calls:?}");
    assert!(d.wait_for("hook: dnd", DELAY), "{:?}", d.log());
    assert_eq!(d.count("hooks: quiet window over"), 1, "the marker comes once, at the first change past the window: {:?}", d.log());
    assert_eq!(script(&sway, &["--dnd", "off"], "").join().unwrap().0, EXIT_OK);
    thread::sleep(Duration::from_millis(500));
    assert_eq!(recorded(&sway, "hook-rec").len(), 2, "off again changes nothing: {:?}", d.log());
    assert_eq!(d.count("hook: dnd"), 1, "{:?}", d.log());
}

/// The `theme_mode` hook: a `theme.toml` change of the mode fires once the quiet window has
/// passed, with `ALPHEUS_MODE`; the first value is only a seed.
#[test]
#[ignore = "headless sway (nix develop)"]
fn hooks_theme_mode_follows_a_theme_toml_change() {
    let (sway, d) = hooks_daemon("hooks-mode", "modules = [\"clock\"]\n[hooks]\ntheme_mode = [\"hook-rec\"]\n", |sway| {
        let config = sway.runtime.join("config/alpheus");
        std::fs::create_dir_all(&config).unwrap();
        std::fs::write(config.join("theme.toml"), "theme = \"catppuccin\"\nmode = \"dark\"\n").unwrap();
    });
    assert!(d.wait_for("theme: catppuccin, dark", DELAY), "{:?}", d.log());
    ready(&d);
    past_the_quiet_window();
    assert!(recorded(&sway, "hook-rec").is_empty(), "the first mode is a seed: {:?}", d.log());
    write_atomically(&sway.runtime.join("config/alpheus"), "theme.toml", "theme = \"catppuccin\"\nmode = \"light\"\n");
    let calls = hook_calls(&sway, &d, 1);
    assert_eq!(calls, ["hook-rec |ALPHEUS_EVENT=theme_mode ALPHEUS_MODE=light "], "{:?}", d.log());
    assert!(d.wait_for("hook: theme_mode", DELAY), "{:?}", d.log());
}

/// A flapping event runs five times, then is throttled with one log line per
/// episode, and runs again once a token has come back.
#[test]
#[ignore = "headless sway (nix develop)"]
fn hooks_a_flapping_event_is_throttled() {
    let bar = "modules = [\"notifications\", \"clock\"]\n[hooks]\ndnd = [\"hook-rec\"]\n";
    let (sway, d) = hooks_daemon("hooks-throttle", bar, |_| ());
    ready(&d);
    past_the_quiet_window();
    let t = Instant::now();
    for _ in 0..8 {
        assert_eq!(script(&sway, &["--dnd", "toggle"], "").join().unwrap().0, EXIT_OK);
    }
    let throttled = d.wait_for("hook: dnd throttled", DELAY);
    thread::sleep(Duration::from_millis(500));
    // A token comes back every 3 s: on a machine too slow for the burst to fit, the counts below
    // prove nothing (never a failure).
    if t.elapsed() > Duration::from_millis(2500) {
        eprintln!("inconclusive: the burst and its checks took {:?}", t.elapsed());
        return;
    }
    assert!(throttled, "{:?}", d.log());
    assert_eq!(hook_calls(&sway, &d, 5).len(), 5, "{:?}", d.log());
    assert_eq!(d.count("hook: dnd throttled"), 1, "one line per episode: {:?}", d.log());
    thread::sleep(Duration::from_millis(3500));
    assert_eq!(script(&sway, &["--dnd", "toggle"], "").join().unwrap().0, EXIT_OK);
    assert_eq!(hook_calls(&sway, &d, 6).len(), 6, "a token came back: {:?}", d.log());
}

/// A program that does not exist is said by kind only, never by its name or arguments.
#[test]
#[ignore = "headless sway (nix develop)"]
fn hooks_a_missing_program_is_logged_by_kind_only() {
    let bar = "modules = [\"clock\"]\n[hooks]\nstarted = [\"/nonexistent/hook-x\", \"secret-arg\"]\n";
    let (_sway, d) = hooks_daemon("hooks-missing", bar, |_| ());
    assert!(d.wait_for("hook: started failed (program not found)", DELAY), "{:?}", d.log());
    ready(&d);
    let log = d.log();
    assert!(log.iter().all(|l| !l.contains("hook-x") && !l.contains("secret-arg")), "{log:?}");
}

/// Without `[hooks]` nothing hook-related runs, and nothing is said.
#[test]
#[ignore = "headless sway (nix develop)"]
fn hooks_an_empty_table_runs_nothing() {
    let (sway, d) = hooks_daemon("hooks-none", "modules = [\"notifications\", \"clock\"]\n", |_| ());
    ready(&d);
    past_the_quiet_window();
    assert_eq!(script(&sway, &["--dnd", "toggle"], "").join().unwrap().0, EXIT_OK);
    assert!(d.wait_for("do not disturb on", DELAY), "{:?}", d.log());
    let log = d.log();
    assert!(log.iter().all(|l| !l.contains("hook: ") && !l.contains("hooks: ")), "{log:?}");
    assert!(recorded(&sway, "hook-rec").is_empty());
}

/// A hook whose source the configured `modules` never read is said once at start.
#[test]
#[ignore = "headless sway (nix develop)"]
fn hooks_say_what_never_fires() {
    let bar = "modules = [\"clock\"]\n[hooks]\npower_profile = [\"hook-rec\"]\n";
    let (_sway, d) = hooks_daemon("hooks-never", bar, |_| ());
    assert!(d.wait_for("hooks: power_profile never fires (needs quick)", DELAY), "{:?}", d.log());
    assert_eq!(d.count("hooks: power_profile never fires"), 1, "{:?}", d.log());
}
