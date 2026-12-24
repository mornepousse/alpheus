//! Energy: profile (powerprofilesctl) and "Keep awake", the toggle of bar.toml's `[quick]
//! keep_awake`.
//!
//! Keep awake is the user's own command and state, as the bar's row has them: the toggle runs as
//! given, and the state is read the way the daemon reads it (`toggle_state`: a file that exists, or
//! a process that runs). With no `toggle` configured the control center hides the tile and never
//! reads it; the `NotConfigured` error below stays as this backend's safety net.
//!
//! Never:
//! - name a program of ours for Keep awake: it is the user's (`[quick]`), never spelled in code;
//! - call the service behind the tool: the tool is the interface, and a missing one leaves the row
//!   or the tab empty rather than failing;
//! - run anything in a test: the fake executor answers (AGENTS.md).
//!
//! See: docs/features/control-center.md, docs/install.md (the tools).

use super::{BResult, BackendError, Env, KeepAwake, run_ok, unparsable};
use crate::exec::Executor;
use std::path::PathBuf;
use std::sync::Arc;

const TOOL: &str = "powerprofilesctl";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profiles {
    pub active: String,
    /// In powerprofilesctl's order (performance, balanced, power-saver).
    pub available: Vec<String>,
}

pub trait Energy: Send + Sync {
    fn profiles(&self) -> BResult<Profiles>;
    fn set_profile(&self, name: &str) -> BResult<()>;
    /// Keep awake's state; None when it cannot be told (no `state` configured, or unreadable).
    /// Not configured is an error whose text the tile shows.
    fn keep_awake(&self) -> BResult<Option<bool>>;
    /// Runs the configured toggle as given: its logic is the user's, not duplicated here.
    fn toggle_keep_awake(&self) -> BResult<()>;
    /// `[quick] night_light`'s state, by Keep awake's rules.
    fn night_light(&self) -> BResult<Option<bool>>;
    /// Runs `[quick] night_light`'s toggle as given.
    fn toggle_night_light(&self) -> BResult<()>;
}

pub struct PowerProfiles {
    exec: Arc<dyn Executor>,
    keep_awake: Option<KeepAwake>,
    /// `[quick] night_light`, read and run as `keep_awake` is.
    night_light: Option<KeepAwake>,
    /// Where a `process:` state looks: `/proc`, unless a test points it elsewhere.
    proc_root: PathBuf,
    /// What a `state` path expands `$VAR` from: injected, never the process's own (only `run.rs` reads that).
    env: Env,
}

impl PowerProfiles {
    pub fn new(exec: Arc<dyn Executor>, keep_awake: Option<KeepAwake>, proc_root: PathBuf, env: Env) -> Self {
        PowerProfiles { exec, keep_awake, night_light: None, proc_root, env }
    }

    /// The same, with `[quick] night_light` (None when it has no `toggle`).
    pub fn with_night_light(mut self, night_light: Option<KeepAwake>) -> Self {
        self.night_light = night_light;
        self
    }

    /// A toggle's state, by `toggle_state`'s forms; not configured is `NotConfigured` naming it.
    fn state_of(&self, toggle: &Option<KeepAwake>, name: &str) -> BResult<Option<bool>> {
        let t = toggle.as_ref().ok_or_else(|| not_configured(name))?;
        Ok(crate::config::toggle_state::read(&t.state, &self.proc_root, &*self.env))
    }

    /// Runs a toggle's configured argv as given.
    fn press(&self, toggle: &Option<KeepAwake>, name: &str) -> BResult<()> {
        let argv = &toggle.as_ref().ok_or_else(|| not_configured(name))?.toggle;
        let (program, args) = argv.split_first().ok_or_else(|| not_configured(name))?;
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        run_ok(&*self.exec, program, &args).map(|_| ())
    }
}

fn not_configured(name: &str) -> BackendError {
    BackendError::NotConfigured(format!("{name} is not configured in bar.toml's [quick]"))
}

impl Energy for PowerProfiles {
    fn profiles(&self) -> BResult<Profiles> {
        parse_list(&run_ok(&*self.exec, TOOL, &["list"])?)
    }

    fn set_profile(&self, name: &str) -> BResult<()> {
        run_ok(&*self.exec, TOOL, &["set", name]).map(|_| ())
    }

    fn keep_awake(&self) -> BResult<Option<bool>> {
        self.state_of(&self.keep_awake, "Keep awake")
    }

    fn toggle_keep_awake(&self) -> BResult<()> {
        self.press(&self.keep_awake, "Keep awake")
    }

    fn night_light(&self) -> BResult<Option<bool>> {
        self.state_of(&self.night_light, "Night light")
    }

    fn toggle_night_light(&self) -> BResult<()> {
        self.press(&self.night_light, "Night light")
    }
}

/// Profile lines: `* name:` (active) or `  name:`; details are indented by 4.
pub fn parse_list(out: &str) -> BResult<Profiles> {
    let mut active = None;
    let mut available = Vec::new();
    for line in out.lines() {
        let (star, rest) = if let Some(r) = line.strip_prefix("* ") {
            (true, r)
        } else if let Some(r) = line.strip_prefix("  ") {
            (false, r)
        } else {
            continue;
        };
        if rest.starts_with(char::is_whitespace) {
            continue; // detail indented by 4 (CpuDriver…)
        }
        let Some(name) = rest.trim_end().strip_suffix(':') else { continue };
        if name.is_empty() || name.contains(char::is_whitespace) {
            continue;
        }
        if star {
            active = Some(name.to_string());
        }
        available.push(name.to_string());
    }
    match active {
        Some(active) => Ok(Profiles { active, available }),
        None => Err(unparsable(TOOL, "no active profile")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exec::fake::FakeExecutor;

    const LIST: &str = include_str!("../../tests/fixtures/powerprofilesctl-list.txt");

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

    fn awake(state: &str) -> Option<KeepAwake> {
        Some(KeepAwake { toggle: vec!["my-awake".into(), "--flip".into()], state: state.into() })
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
        let night = Some(KeepAwake { toggle: vec!["night-flip".into()], state: format!("file:{}", dir.join("night").display()) });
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
}
