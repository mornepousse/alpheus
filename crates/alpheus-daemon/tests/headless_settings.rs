//! The daemon restarting itself for a change of the control center's settings, on the isolated
//! headless sway (`tests/common`): a temporary runtime and state directory, a cleared environment,
//! never the user's session or daemon.
//! `nix develop -c cargo test -p alpheus-daemon --test headless_settings -- --include-ignored`

mod common;

use alpheus_common::launcher_ipc::{Reply, Request, SettingsVerb};
use alpheus_common::wire::settings::{Origin, decode};
use common::{Backend, DaemonOptions, Sway, launcher, start_daemon_with};
use std::thread;
use std::time::Duration;

const DELAY: Duration = Duration::from_secs(10);
const BAR: &str = "modules = [\"workspaces\", \"clock\"]\n";

fn settings(sway: &Sway, verb: SettingsVerb) -> Reply {
    launcher(sway, &Request::Settings(verb))
}

fn started(name: &str) -> (Sway, common::Daemon) {
    let sway = Sway::start(name, 1);
    let d = start_daemon_with(&sway, &DaemonOptions { bar_toml: Some(BAR), backend: Backend::Sway, ..DaemonOptions::default() });
    assert!(d.wait_for("bar placed on HEADLESS-1", DELAY), "{:?}", d.log());
    assert!(d.wait_for("launcher socket ready", DELAY), "{:?}", d.log());
    (sway, d)
}

/// Adds the Bluetooth module through the verbs and waits for the restarted daemon.
fn add_bluetooth(sway: &Sway, d: &common::Daemon) {
    let value = r#"["workspaces", "clock", "bluetooth"]"#;
    let check = settings(sway, SettingsVerb::Check { key: "modules".into(), value: value.into() });
    assert!(matches!(check, Reply::Restart(_)), "a source starts: {check:?}");
    assert_eq!(settings(sway, SettingsVerb::Set { key: "modules".into(), value: value.into() }), Reply::Done);
    assert!(d.wait_for("settings: restarting", DELAY), "{:?}", d.log());
    assert!(d.wait_for_count("launcher socket ready", 2, DELAY), "the new image serves the socket again: {:?}", d.log());
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn a_restart_applies_the_saved_modules_once_with_the_same_pid() {
    let (sway, mut d) = started("settings-restart");
    let pid = d.pid();
    add_bluetooth(&sway, &d);
    // Quiet for a while: the restarted daemon read the file and does not restart again.
    thread::sleep(Duration::from_secs(2));
    assert_eq!(d.count("settings: restarting"), 1, "{:?}", d.log());
    assert_eq!(d.count("launcher socket ready"), 2, "{:?}", d.log());
    assert!(d.count("settings: 1 saved settings in use") >= 1, "the new image applied the file: {:?}", d.log());
    assert!(d.child.try_wait().unwrap().is_none(), "same process, still running");
    assert_eq!(d.pid(), pid);
    let Reply::Settings(text) = settings(&sway, SettingsVerb::List) else { panic!("a listing") };
    let body = decode(&text).unwrap();
    let modules = body.rows.iter().find(|r| r.key.path == "modules").expect("the modules row");
    assert_eq!(modules.origin, Origin::Saved);
    assert!(modules.value.contains("bluetooth"), "{}", modules.value);
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn the_restarted_daemon_stops_on_sigterm() {
    let (sway, mut d) = started("settings-restart-term");
    add_bluetooth(&sway, &d);
    d.signal(libc::SIGTERM);
    assert_eq!(d.exit(Duration::from_millis(3000)), Some(0), "the signals are unblocked again: {:?}", d.log());
}

fn wait_until(mut ok: impl FnMut() -> bool) -> bool {
    for _ in 0..100 {
        if ok() {
            return true;
        }
        thread::sleep(Duration::from_millis(100));
    }
    false
}

fn set(sway: &Sway, key: &str, value: &str) -> Reply {
    settings(sway, SettingsVerb::Set { key: key.into(), value: value.into() })
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn height_and_font_apply_without_a_restart() {
    let (sway, mut d) = started("settings-height");
    let pid = d.pid();
    assert!(wait_until(|| sway.workspace_y() == Some(22)), "the flat bar reserves its height: {:?}", sway.workspace_y());
    assert_eq!(set(&sway, "height", "30"), Reply::Done);
    assert!(wait_until(|| sway.workspace_y() == Some(30)), "the exclusive zone follows: {:?} {:?}", sway.workspace_y(), d.log());
    assert_eq!(set(&sway, "font.size", "15.0"), Reply::Done);
    assert_eq!(set(&sway, "height", "26"), Reply::Done);
    assert!(wait_until(|| sway.workspace_y() == Some(26)), "after a font change too: {:?} {:?}", sway.workspace_y(), d.log());
    assert_eq!(set(&sway, "clock.format", r#""%H:%M:%S""#), Reply::Done);
    assert_eq!(set(&sway, "clock.format", r#""%H:%M""#), Reply::Done);
    assert_eq!(d.count("settings: restarting"), 0, "{:?}", d.log());
    assert_eq!(d.count("launcher socket ready"), 1, "{:?}", d.log());
    assert!(d.child.try_wait().unwrap().is_none(), "same process, still running");
    assert_eq!(d.pid(), pid);
}

#[test]
#[ignore = "headless sway (nix develop)"]
fn modules_order_applies_without_a_restart() {
    let (sway, mut d) = started("settings-modules");
    let pid = d.pid();
    let reordered = r#"["clock", "workspaces"]"#;
    assert_eq!(settings(&sway, SettingsVerb::Check { key: "modules".into(), value: reordered.into() }), Reply::Done);
    assert_eq!(set(&sway, "modules", reordered), Reply::Done);
    thread::sleep(Duration::from_secs(1));
    assert_eq!(d.count("settings: restarting"), 0, "{:?}", d.log());
    assert!(d.child.try_wait().unwrap().is_none(), "same process, still running");
    assert_eq!(d.pid(), pid);
    let Reply::Settings(text) = settings(&sway, SettingsVerb::List) else { panic!("a listing") };
    let body = decode(&text).unwrap();
    let modules = body.rows.iter().find(|r| r.key.path == "modules").expect("the modules row");
    assert!(modules.value.starts_with("[\"clock\""), "{}", modules.value);
}
