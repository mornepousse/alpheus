//! The failed-units module and the kill list.

use super::*;

// ---- The failed-units module. Two private buses: the system one and
// the session one each carry a `FakeSystemd`; the compositor is the headless sway. ----

/// The bar with the failed count and the clock only: no hue but the error role's could be red.
const FAILED_BAR: &str = "modules = [\"workspaces\", \"failed\", \"clock\"]\n";

/// A daemon on two private buses, `system` and `user` systemd managers with those counts; returned
/// once the bar is placed and both counts were read.
fn failed_daemon(
    name: &str,
    bar_toml: &str,
    system: u32,
    user: u32,
    extra_env: impl FnOnce(&Sway),
) -> (Sway, PrivateBus, PrivateBus, FakeSystemd, FakeSystemd, Daemon) {
    let sway = Sway::start(name, 1);
    extra_env(&sway);
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("theme.toml"), "theme = \"catppuccin\"\nmode = \"dark\"\nmodule_colors = \"none\"\n").unwrap();
    let (sys_bus, user_bus) = (PrivateBus::start(&format!("{name}-sys")), PrivateBus::start(&format!("{name}-user")));
    let (sys, usr) = (FakeSystemd::serve(&sys_bus, system), FakeSystemd::serve(&user_bus, user));
    let d = start_daemon_with(
        &sway,
        &DaemonOptions {
            bar_toml: Some(bar_toml),
            system_bus: Some(&sys_bus.address),
            session_bus: Some(&user_bus.address),
            backend: Backend::Sway,
            ..DaemonOptions::default()
        },
    );
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    (sway, sys_bus, user_bus, sys, usr, d)
}

/// Both managers' counts were read (the module is on), and the bar drawn.
fn failed_counts_read(sys: &FakeSystemd, usr: &FakeSystemd) {
    sys.wait_until("the system count read", |s| s.calls("Get") >= 1);
    usr.wait_until("the user count read", |s| s.calls("Get") >= 1);
    thread::sleep(Duration::from_millis(300));
}

fn error_red_on_the_bar(sway: &Sway) -> bool {
    sway.screenshot("HEADLESS-1").is_some_and(|s| on_the_bar(&s, privacy_red()).is_some())
}

/// Nothing drawn at 0; a count pushed by a subscribed manager draws `󰀦 N` in the error
/// role and it goes again at 0. Either manager's count counts. `[failed]` is left at its defaults:
/// `subscribe` is on by default, so both managers are subscribed with no key written.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn failed_module_shows_only_above_zero() {
    let (sway, _sys_bus, _user_bus, sys, usr, d) = failed_daemon("failed-shows", FAILED_BAR, 0, 0, |_| ());
    failed_counts_read(&sys, &usr);
    assert!(!error_red_on_the_bar(&sway), "nothing at zero: {:?}", d.log());
    sys.wait_until("the system subscription", |s| s.subscribers() == 1);
    usr.wait_until("the user subscription", |s| s.subscribers() == 1);
    sys.set_failed(1);
    assert!(sway.wait_for_screen("HEADLESS-1", |s| on_the_bar(s, privacy_red()).is_some()), "never drawn: {:?}", d.log());
    sys.set_failed(0);
    assert!(sway.wait_for_screen("HEADLESS-1", |s| on_the_bar(s, privacy_red()).is_none()), "never gone: {:?}", d.log());
    // The user manager's count alone shows too.
    usr.set_failed(2);
    assert!(sway.wait_for_screen("HEADLESS-1", |s| on_the_bar(s, privacy_red()).is_some()), "the user count: {:?}", d.log());
    assert_eq!(sys.calls("GetAll") + usr.calls("GetAll"), 0, "the Manager's Environment is never asked for");
}

/// With `subscribe = false` a change shows only when something asks: `alpheus-launch
/// --failed-refresh` makes the daemon read both managers (the system one through the D-Bus
/// thread, the user one on the loop). The system count alone is changed: a verb that skipped the
/// poke would leave the bar as it was.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn failed_module_follows_failed_refresh_unsubscribed() {
    let toml = format!("{FAILED_BAR}[failed]\nsubscribe = false\n");
    let (sway, _sys_bus, _user_bus, sys, usr, d) = failed_daemon("failed-refresh", &toml, 0, 0, |_| ());
    failed_counts_read(&sys, &usr);
    ready(&d);
    assert_eq!((sys.calls("Subscribe"), usr.calls("Subscribe")), (0, 0), "[failed] subscribe = false");
    sys.set_failed(1);
    thread::sleep(Duration::from_millis(800));
    assert!(!error_red_on_the_bar(&sway), "no subscription, no push: {:?}", d.log());
    let user_reads = usr.calls("Get");
    assert_eq!(script(&sway, &["--failed-refresh"], "").join().unwrap(), (EXIT_OK, String::new(), String::new()));
    assert!(sway.wait_for_screen("HEADLESS-1", |s| on_the_bar(s, privacy_red()).is_some()), "never drawn after the verb: {:?}", d.log());
    thread::sleep(Duration::from_millis(300));
    assert_eq!(usr.calls("Get"), user_reads + 1, "the user manager was read once more, not twice (one read per refresh)");
    // And back to zero by the verb as well.
    sys.set_failed(0);
    assert_eq!(script(&sway, &["--failed-refresh"], "").join().unwrap().0, EXIT_OK);
    assert!(sway.wait_for_screen("HEADLESS-1", |s| on_the_bar(s, privacy_red()).is_none()), "never gone: {:?}", d.log());
}

/// `[failed] user_units = false`: the session bus is never asked (no `Get`, no `Subscribe`), the
/// system count alone shows.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn failed_user_units_off_never_touches_the_session_bus() {
    let toml = format!("{FAILED_BAR}[failed]\nuser_units = false\n");
    let (sway, _sys_bus, _user_bus, sys, usr, d) = failed_daemon("failed-nouser", &toml, 1, 5, |_| ());
    sys.wait_until("the system count read", |s| s.calls("Get") >= 1);
    thread::sleep(Duration::from_millis(500));
    assert_eq!((usr.calls("Get"), usr.calls("Subscribe")), (0, 0), "{:?}", d.log());
    assert!(d.log().iter().all(|l| !l.contains("the user manager")), "no user client started: {:?}", d.log());
    assert!(sway.wait_for_screen("HEADLESS-1", |s| on_the_bar(s, privacy_red()).is_some()), "the system count shows: {:?}", d.log());
    assert_eq!(script(&sway, &["--failed-refresh"], "").join().unwrap().0, EXIT_OK);
    thread::sleep(Duration::from_millis(300));
    assert_eq!(usr.calls("Get"), 0, "a refresh reads no user count either: {:?}", d.log());
}

/// With `battery` in `modules` (the D-Bus thread is up) and no `failed`, neither manager is read,
/// nothing is subscribed to, and no systemd match rule is added on either bus: the domain and the
/// user client cost nothing unless asked for.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn failed_module_off_with_the_dbus_thread_up_touches_no_systemd() {
    let sway = Sway::start("failed-off-battery", 1);
    let config = sway.runtime.join("config/alpheus");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("theme.toml"), "theme = \"catppuccin\"\nmode = \"dark\"\n").unwrap();
    let (sys_bus, user_bus) = (PrivateBus::start("failed-off-battery-sys"), PrivateBus::start("failed-off-battery-user"));
    let (sys_watch, user_watch) = (common::MatchMonitor::start(&sys_bus), common::MatchMonitor::start(&user_bus));
    let (sys, usr) = (FakeSystemd::serve(&sys_bus, 3), FakeSystemd::serve(&user_bus, 3));
    let d = start_daemon_with(
        &sway,
        &DaemonOptions {
            bar_toml: Some("modules = [\"workspaces\", \"battery\", \"clock\"]\n"),
            system_bus: Some(&sys_bus.address),
            session_bus: Some(&user_bus.address),
            backend: Backend::Sway,
            ..DaemonOptions::default()
        },
    );
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    ready(&d);
    // The system bus's rules prove the monitor works and the D-Bus thread is up (UPower's).
    let until = Instant::now() + DELAY;
    while sys_watch.rules().is_empty() && Instant::now() < until {
        thread::sleep(Duration::from_millis(50));
    }
    thread::sleep(Duration::from_millis(500));
    let (system_rules, user_rules) = (sys_watch.rules(), user_watch.rules());
    assert!(!system_rules.is_empty(), "the D-Bus thread added its rules: {:?}", d.log());
    assert!(system_rules.iter().chain(&user_rules).all(|r| !r.contains("systemd1")), "{system_rules:?} {user_rules:?}");
    assert_eq!((sys.calls("Get"), sys.calls("Subscribe"), usr.calls("Get"), usr.calls("Subscribe")), (0, 0, 0, 0), "{:?}", d.log());
}

/// The verb with the module off: Done, and nothing is read.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn failed_refresh_without_the_module_is_done_and_reads_nothing() {
    let (sway, _sys_bus, _user_bus, sys, usr, d) = failed_daemon("failed-off", "modules = [\"workspaces\", \"clock\"]\n", 0, 0, |_| ());
    ready(&d);
    assert_eq!(script(&sway, &["--failed-refresh"], "").join().unwrap(), (EXIT_OK, String::new(), String::new()));
    thread::sleep(Duration::from_millis(300));
    assert_eq!((sys.calls("Get"), usr.calls("Get")), (0, 0), "nothing read: {:?}", d.log());
}

/// `failed_units` fires on a change of the total (past the quiet window), with
/// both counts in its environment, and not twice for a total that did not change.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn the_failed_units_hook_fires_on_change() {
    let toml = format!("{FAILED_BAR}[failed]\nsubscribe = true\n[hooks]\nfailed_units = [\"hook-rec\"]\n");
    let (sway, _sys_bus, _user_bus, sys, usr, d) = failed_daemon("failed-hook", &toml, 0, 0, |sway| {
        fake_env_recorder(sway, "hook-rec");
    });
    failed_counts_read(&sys, &usr);
    sys.wait_until("the system subscription", |s| s.subscribers() == 1);
    usr.wait_until("the user subscription", |s| s.subscribers() == 1);
    assert!(recorded(&sway, "hook-rec").is_empty(), "the first total is a seed: {:?}", d.log());
    past_the_quiet_window();
    sys.set_failed(2);
    let calls = hook_calls(&sway, &d, 1);
    assert_eq!(
        calls[0], "hook-rec |ALPHEUS_EVENT=failed_units ALPHEUS_FAILED=2 ALPHEUS_FAILED_SYSTEM=2 ALPHEUS_FAILED_USER=0 ",
        "{calls:?}"
    );
    usr.set_failed(1);
    let calls = hook_calls(&sway, &d, 2);
    assert_eq!(
        calls[1], "hook-rec |ALPHEUS_EVENT=failed_units ALPHEUS_FAILED=3 ALPHEUS_FAILED_SYSTEM=2 ALPHEUS_FAILED_USER=1 ",
        "{calls:?}"
    );
    // The same count again is no change of the total: no third run.
    sys.set_failed(2);
    thread::sleep(Duration::from_millis(500));
    assert_eq!(recorded(&sway, "hook-rec").len(), 2, "no more than the changes of the total: {:?}", d.log());
    assert!(d.wait_for("hook: failed_units", DELAY), "{:?}", d.log());
    assert!(d.log().iter().filter(|l| l.contains("hook")).all(|l| !l.contains("ALPHEUS")), "the log names the event only: {:?}", d.log());
}

/// Both managers already failing at start: one notice, not one per manager (the notice waits for
/// both to answer once, so it carries the total).
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn the_failed_notice_at_start_is_one_with_the_total() {
    let toml = "modules = [\"workspaces\", \"notifications\", \"failed\", \"clock\"]\n[failed]\nsubscribe = true\nnotify = true\n";
    let (_sway, _sys_bus, _user_bus, sys, usr, d) = failed_daemon("failed-notice-start", toml, 2, 1, |_| ());
    failed_counts_read(&sys, &usr);
    assert!(d.wait_for_count("failed: notice", 1, DELAY), "{:?}", d.log());
    thread::sleep(Duration::from_secs(1));
    assert_eq!(d.count("failed: notice"), 1, "one notice for both managers: {:?}", d.log());
}

/// With `[failed] notify` and the notifications module, a total that rises
/// above the last notified sends one notice; the same total, or a fall, none; zero re-arms it.
#[test]
#[ignore = "headless sway and dbus-daemon (nix develop)"]
fn the_failed_notice_goes_on_a_rise_and_is_rearmed_at_zero() {
    let toml = "modules = [\"workspaces\", \"notifications\", \"failed\", \"clock\"]\n[failed]\nsubscribe = true\nnotify = true\n";
    let (_sway, _sys_bus, _user_bus, sys, usr, d) = failed_daemon("failed-notice", toml, 0, 0, |_| ());
    failed_counts_read(&sys, &usr);
    assert!(d.wait_for("bell: serving", DELAY), "{:?}", d.log());
    sys.wait_until("the system subscription", |s| s.subscribers() == 1);
    sys.set_failed(1);
    assert!(d.wait_for_count("failed: notice", 1, DELAY), "{:?}", d.log());
    sys.set_failed(2);
    assert!(d.wait_for_count("failed: notice", 2, DELAY), "{:?}", d.log());
    sys.set_failed(1);
    thread::sleep(Duration::from_millis(500));
    assert_eq!(d.count("failed: notice"), 2, "a fall is no notice: {:?}", d.log());
    sys.set_failed(0);
    thread::sleep(Duration::from_millis(300));
    sys.set_failed(1);
    assert!(d.wait_for_count("failed: notice", 3, DELAY), "re-armed at zero: {:?}", d.log());
}

/// The kill list, `--kill`: Enter sends SIGTERM to a `sleep` the test started (it exits by that
/// signal); a second child that ignores SIGTERM takes Ctrl+Enter then Enter and dies of SIGKILL.
/// The daemon reads `proc_dir`, a folder of the test's own holding only a symlink to each child's
/// `/proc/<pid>`, never the real `/proc`: the list can show nothing else, so no process of the
/// person running the test can be signalled. Each open logs how many rows it has, and the test
/// asserts exactly one before each Enter. No log line holds a name, a pid or a command line.
#[test]
#[ignore = "headless sway and wtype (nix develop)"]
fn kill_list_opens_and_signals_by_enter() {
    use std::os::unix::process::ExitStatusExt;
    let (sway, _hypr) = compositor("kill-list", 1);
    let proc_dir = sway.runtime.join("proc");
    std::fs::create_dir_all(&proc_dir).unwrap();
    std::os::unix::fs::symlink("/proc/uptime", proc_dir.join("uptime")).unwrap();
    let toml = format!("proc_dir = {:?}\n", proc_dir.display().to_string());
    let mut d = start_daemon_with(&sway, &DaemonOptions { launcher_toml: Some(&toml), ..DaemonOptions::default() });
    ready(&d);
    // Lists a child of the test, and only it: the folder's one entry.
    let list = |child: &GroupChild| {
        std::os::unix::fs::symlink(format!("/proc/{}", child.id()), proc_dir.join(child.id().to_string())).unwrap();
    };
    let mut sleeper = GroupChild::spawn(Command::new("sleep").arg("600"));
    list(&sleeper);
    // A program that ignores SIGTERM: the shell traps it.
    let mut stubborn = GroupChild::spawn(Command::new("sh").args(["-c", "trap '' TERM; while :; do sleep 1; done"]));
    thread::sleep(Duration::from_millis(300));
    assert_eq!(launcher(&sway, &Request::Kill), Reply::Done);
    assert!(d.wait_for(SHOWN, DELAY), "{:?}", d.log());
    assert_eq!(d.count(SCAN_STARTED), 0, "the kill list scans no application: {:?}", d.log());
    assert!(d.wait_for("kill list: 1 listed", DELAY), "exactly one row before Enter: {:?}", d.log());
    // Enter: SIGTERM to the one row.
    assert!(wtype(&sway, &["-s", "300", "-k", "Return"]).success());
    let status = wait_for_exit(&mut sleeper);
    assert_eq!(status.signal(), Some(15), "ended by SIGTERM: {status:?} {:?}", d.log());
    assert!(d.wait_for("kill list: signal", DELAY), "{:?}", d.log());
    // wtype's keyboard goes with its process: the box closes on the lost focus; open it again on
    // the other child alone.
    assert!(d.wait_for("launcher closed (focus lost)", DELAY), "{:?}", d.log());
    std::fs::remove_file(proc_dir.join(sleeper.id().to_string())).unwrap();
    list(&stubborn);
    assert_eq!(launcher(&sway, &Request::Kill), Reply::Done);
    assert!(d.wait_for_count(SHOWN, 2, DELAY), "{:?}", d.log());
    assert!(d.wait_for_count("kill list: 1 listed", 2, DELAY), "exactly one row before Enter: {:?}", d.log());
    // Ctrl+Enter asks; Enter 0.6 s later kills.
    assert!(wtype(&sway, &["-s", "300", "-M", "ctrl", "-k", "Return", "-m", "ctrl", "-s", "600", "-k", "Return"]).success());
    let status = wait_for_exit(&mut stubborn);
    assert_eq!(status.signal(), Some(9), "ended by SIGKILL: {status:?} {:?}", d.log());
    assert!(
        d.log().iter().all(|l| !l.contains("sleep") && !l.contains("trap")),
        "never a name or a command line in the log: {:?}",
        d.log()
    );
    assert_eq!(d.exit(Duration::from_millis(100)), None, "the bar keeps running");
}

/// Waits (at most `DELAY`) for the harness's own child to exit; its status.
fn wait_for_exit(child: &mut GroupChild) -> std::process::ExitStatus {
    let t = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return status;
        }
        assert!(t.elapsed() < DELAY, "the child was never signalled");
        thread::sleep(Duration::from_millis(50));
    }
}

// `alpheus-launch --capture select` end to end, on the Sway backend: the area selector alone.
// Nothing is captured; the log says only that an area was selected or that nothing was (never the
// geometry), so a geometry is pinned by the model's own tests.
