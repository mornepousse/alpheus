//! Tests of the power profiles and the two configured toggles: the list read, the exact commands, the states.

use crate::backends::energy::power_profiles::{PowerProfiles, parse_list};
use crate::backends::energy::*;
use crate::backends::env::Env;
use alpheus_common::backends::error::BackendError;
use alpheus_common::backends::power::keep_awake::KeepAwake;
use alpheus_common::backends::result::BResult;
use alpheus_common::exec::fake::FakeExecutor;
use std::path::PathBuf;
use std::sync::Arc;

const LIST: &str = include_str!("../../../tests/fixtures/powerprofilesctl-list.txt");

fn no_env() -> Env {
    Arc::new(|_| None)
}

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("alpheus-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn parses_the_real_list() {
    let p = parse_list(LIST).unwrap();
    assert_eq!(p.active, "balanced");
    assert_eq!(p.available, vec!["performance", "balanced", "power-saver"]);
}

#[test]
fn list_without_an_active_profile() {
    assert!(parse_list("").is_err());
    assert!(parse_list("  performance:\n").is_err());
}

#[test]
fn detail_without_a_value_ignored() {
    // An empty detail ("PlatformDriver:\t") ends with ":" once trimmed.
    let p = parse_list("* balanced:\n    PlatformDriver:\t\n  power-saver:\n").unwrap();
    assert_eq!(p.available, vec!["balanced", "power-saver"]);
}

#[expect(clippy::unnecessary_wraps, reason = "a fixture for the `Option` field the tests compare")]
fn awake(state: &str) -> Option<KeepAwake> {
    Some(KeepAwake { toggle: alpheus_common::exec::argv::Argv::fixed(&["my-awake", "--flip"]), state: state.into() })
}

#[test]
fn exact_commands() {
    let f = Arc::new(FakeExecutor::new());
    f.ok("powerprofilesctl list", LIST);
    f.ok("powerprofilesctl set power-saver", "");
    let e = PowerProfiles::new(f.clone(), None, PathBuf::from("/nonexistent"), no_env());
    assert_eq!(e.profiles().unwrap().active, "balanced");
    e.set_profile("power-saver").unwrap();
    assert_eq!(f.calls(), vec!["powerprofilesctl list", "powerprofilesctl set power-saver"]);
}

#[test]
fn the_toggle_runs_the_configured_argv() {
    let f = Arc::new(FakeExecutor::new());
    f.ok("my-awake --flip", "");
    let e = PowerProfiles::new(f.clone(), awake(""), PathBuf::from("/nonexistent"), no_env());
    e.toggle_keep_awake().unwrap();
    assert_eq!(f.calls(), vec!["my-awake --flip"]);
}

#[test]
fn the_tile_reads_the_file_form() {
    let dir = temp_dir("awake-file");
    let flag = dir.join("flag");
    let e = PowerProfiles::new(Arc::new(FakeExecutor::new()), awake(&format!("file:{}", flag.display())), dir.clone(), no_env());
    assert_eq!(e.keep_awake(), Ok(Some(false)));
    std::fs::write(&flag, "").unwrap();
    assert_eq!(e.keep_awake(), Ok(Some(true)));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_tile_reads_the_process_form() {
    // A fake /proc: one numeric folder whose comm names the process.
    let proc = temp_dir("awake-proc");
    std::fs::create_dir_all(proc.join("4242")).unwrap();
    std::fs::write(proc.join("4242/comm"), "awakeprog\n").unwrap();
    let on = PowerProfiles::new(Arc::new(FakeExecutor::new()), awake("process:awakeprog"), proc.clone(), no_env());
    assert_eq!(on.keep_awake(), Ok(Some(true)));
    let off = PowerProfiles::new(Arc::new(FakeExecutor::new()), awake("process:other"), proc.clone(), no_env());
    assert_eq!(off.keep_awake(), Ok(Some(false)));
    let _ = std::fs::remove_dir_all(proc);
}

#[test]
fn the_state_path_expands_with_the_injected_environment() {
    let dir = temp_dir("awake-env");
    std::fs::write(dir.join("flag"), "").unwrap();
    let state = "file:$XDG_RUNTIME_DIR/flag";
    let root = dir.clone();
    let env: Env = Arc::new(move |k| (k == "XDG_RUNTIME_DIR").then(|| root.clone().into_os_string()));
    let e = PowerProfiles::new(Arc::new(FakeExecutor::new()), awake(state), PathBuf::from("/nonexistent"), env);
    assert_eq!(e.keep_awake(), Ok(Some(true)));
    // Without the injected variable the path cannot be expanded, whatever the process has set.
    let bare = PowerProfiles::new(Arc::new(FakeExecutor::new()), awake(state), PathBuf::from("/nonexistent"), no_env());
    assert_eq!(bare.keep_awake(), Ok(None));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_empty_state_is_unknown() {
    let e = PowerProfiles::new(Arc::new(FakeExecutor::new()), awake(""), PathBuf::from("/nonexistent"), no_env());
    assert_eq!(e.keep_awake(), Ok(None));
}

/// One of the two `[quick]` toggles, with the way to build, read and press it.
struct Kind {
    name: &'static str,
    build: fn(Arc<FakeExecutor>, Option<KeepAwake>, PathBuf, Env) -> PowerProfiles,
    read: fn(&PowerProfiles) -> BResult<Option<bool>>,
    toggle: fn(&PowerProfiles) -> BResult<()>,
}

fn kinds() -> [Kind; 2] {
    [
        Kind {
            name: "Keep awake",
            build: |f, t, proc, env| PowerProfiles::new(f, t, proc, env),
            read: |e| e.keep_awake(),
            toggle: |e| e.toggle_keep_awake(),
        },
        Kind {
            name: "Night light",
            build: |f, t, proc, env| PowerProfiles::new(f, None, proc, env).with_night_light(t),
            read: |e| e.night_light(),
            toggle: |e| e.toggle_night_light(),
        },
    ]
}

/// Night light reads and presses exactly as Keep awake does (the keep-awake table, for both).
#[test]
fn night_light_follows_keep_awakes_rules() {
    for k in kinds() {
        let dir = temp_dir(&format!("both-{}", k.name.replace(' ', "-")));
        let nowhere = || PathBuf::from("/nonexistent");
        // Not configured: its own sentence, nothing run.
        let f = Arc::new(FakeExecutor::new());
        let e = (k.build)(f.clone(), None, nowhere(), no_env());
        let want = BackendError::NotConfigured(format!("{} is not configured in bar.toml's [quick]", k.name));
        assert_eq!(((k.read)(&e), (k.toggle)(&e)), (Err(want.clone()), Err(want)), "{}", k.name);
        assert!(f.calls().is_empty());
        // The toggle runs as given.
        let f = Arc::new(FakeExecutor::new());
        f.ok("my-awake --flip", "");
        (k.toggle)(&(k.build)(f.clone(), awake(""), nowhere(), no_env())).unwrap();
        assert_eq!(f.calls(), vec!["my-awake --flip"], "{}", k.name);
        // An empty state is unknown; a file form follows the file; a process form the process.
        let f = || Arc::new(FakeExecutor::new());
        assert_eq!((k.read)(&(k.build)(f(), awake(""), nowhere(), no_env())), Ok(None), "{}", k.name);
        let flag = dir.join("flag");
        let e = (k.build)(f(), awake(&format!("file:{}", flag.display())), dir.clone(), no_env());
        assert_eq!((k.read)(&e), Ok(Some(false)), "{}", k.name);
        std::fs::write(&flag, "").unwrap();
        assert_eq!((k.read)(&e), Ok(Some(true)), "{}", k.name);
        std::fs::create_dir_all(dir.join("4242")).unwrap();
        std::fs::write(dir.join("4242/comm"), "awakeprog\n").unwrap();
        let on = (k.build)(f(), awake("process:awakeprog"), dir.clone(), no_env());
        let off = (k.build)(f(), awake("process:other"), dir.clone(), no_env());
        assert_eq!(((k.read)(&on), (k.read)(&off)), (Ok(Some(true)), Ok(Some(false))), "{}", k.name);
        // The injected environment expands a path; without it the state is unknown.
        let root = dir.clone();
        let env: Env = Arc::new(move |v| (v == "XDG_RUNTIME_DIR").then(|| root.clone().into_os_string()));
        let e = (k.build)(f(), awake("file:$XDG_RUNTIME_DIR/flag"), nowhere(), env);
        assert_eq!((k.read)(&e), Ok(Some(true)), "{}", k.name);
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// The two toggles are separate: each is read from, and run with, its own configuration.
#[test]
fn the_two_toggles_do_not_share_a_state() {
    let dir = temp_dir("two-toggles");
    std::fs::write(dir.join("awake"), "").unwrap();
    let f = Arc::new(FakeExecutor::new());
    f.ok("night-flip", "");
    let night = Some(KeepAwake {
        toggle: alpheus_common::exec::argv::Argv::fixed(&["night-flip"]),
        state: format!("file:{}", dir.join("night").display()),
    });
    let e = PowerProfiles::new(f.clone(), awake(&format!("file:{}", dir.join("awake").display())), dir.clone(), no_env())
        .with_night_light(night);
    assert_eq!((e.keep_awake(), e.night_light()), (Ok(Some(true)), Ok(Some(false))));
    e.toggle_night_light().unwrap();
    assert_eq!(f.calls(), vec!["night-flip"], "Night light runs its own toggle, never Keep awake's");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn no_keep_awake_says_not_configured() {
    let f = Arc::new(FakeExecutor::new());
    let e = PowerProfiles::new(f.clone(), None, PathBuf::from("/nonexistent"), no_env());
    let want = BackendError::NotConfigured("Keep awake is not configured in bar.toml's [quick]".into());
    assert_eq!(e.keep_awake(), Err(want.clone()));
    assert_eq!(e.toggle_keep_awake(), Err(want));
    assert!(f.calls().is_empty());
}
