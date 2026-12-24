//! Session power. Lock, log out, reboot and power off run the commands of bar.toml's `[quick]`
//! (`SessionCommands`, the same ones as the bar's power menu); an empty command hides its action.
//! They start detached, as the bar starts them. There is no Suspend: alpheus never handles sleep.
//!
//! Never:
//! - spell a session command out in code: they are the user's (`[quick]`), with neutral defaults;
//! - call the service behind the tool: the tool is the interface, and a missing one leaves the row
//!   or the tab empty rather than failing;
//! - run anything in a test: the fake executor answers (AGENTS.md).
//!
//! See: docs/features/control-center.md, docs/install.md (the tools), docs/decisions.md ("The
//! control center's session actions use bar.toml's `[quick]` commands").

use super::{BResult, BackendError, exec_error};
use crate::config::power_menu::{PowerConfig, check_power};
use crate::config::toggle_state::state_form;
use crate::exec::Executor;
use crate::local_time::wall_clock::parse_clock;
use crate::scope;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// `[quick]`'s four session commands, run as given and never through a shell (an empty one hides
/// its action), and the other `[quick]` and `[power]` keys the control center reads as the panel
/// does. The daemon's `QuickConfig` takes its defaults from here, so the bar and the control center
/// cannot drift apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionCommands {
    pub lock: Vec<String>,
    pub logout: Vec<String>,
    pub reboot: Vec<String>,
    pub poweroff: Vec<String>,
    /// `[quick] keep_awake`, as the daemon reads it; None when it has no `toggle` (the daemon
    /// hides its row, and the control center hides its tile).
    pub keep_awake: Option<KeepAwake>,
    /// `[quick] night_light`, read as `keep_awake` is; None when it has no `toggle`.
    pub night_light: Option<KeepAwake>,
    /// `[quick] kbd_backlight`: false hides the keyboard backlight row.
    pub kbd_backlight: bool,
    /// `[quick] kbd_backlight_dir` (absolute): where the LEDs are listed, read and never written.
    pub kbd_backlight_dir: PathBuf,
    /// `[quick] airplane`: false hides the airplane mode row.
    pub airplane: bool,
    /// `[quick] rfkill_dir` (absolute): where the radios' switches are listed, read and never written.
    pub rfkill_dir: PathBuf,
    /// `[quick] dnd_until` as `(hour, minute)`: the do-not-disturb choice `Until`.
    pub dnd_until: (u32, u32),
    /// `[power]`: the menu's own rows and countdown.
    pub power: PowerConfig,
}

/// `[quick] keep_awake = { toggle, state }`: the command that flips Keep awake, run as given and
/// never through a shell, and where its state is read from (`toggle_state`'s forms; "" is unknown).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeepAwake {
    pub toggle: Vec<String>,
    pub state: String,
}

impl Default for SessionCommands {
    /// Neutral: the lock by `alpheus-lock`, reboot and power off through systemd, no log out.
    fn default() -> Self {
        let argv = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        SessionCommands {
            lock: argv(&["alpheus-lock"]),
            logout: Vec::new(),
            reboot: argv(&["systemctl", "reboot"]),
            poweroff: argv(&["systemctl", "poweroff"]),
            keep_awake: None,
            night_light: None,
            kbd_backlight: true,
            kbd_backlight_dir: PathBuf::from("/sys/class/leds"),
            airplane: true,
            rfkill_dir: PathBuf::from("/sys/class/rfkill"),
            dnd_until: (8, 0),
            power: PowerConfig::default(),
        }
    }
}

/// The `[quick]` keys this module reads; every other key of bar.toml is the daemon's business.
#[derive(Deserialize, Default)]
struct RawFile {
    quick: Option<RawQuick>,
    power: Option<PowerConfig>,
}

#[derive(Deserialize, Default)]
struct RawQuick {
    lock: Option<Vec<String>>,
    logout: Option<Vec<String>>,
    reboot: Option<Vec<String>>,
    poweroff: Option<Vec<String>>,
    keep_awake: Option<RawToggle>,
    night_light: Option<RawToggle>,
    kbd_backlight: Option<bool>,
    kbd_backlight_dir: Option<PathBuf>,
    airplane: Option<bool>,
    rfkill_dir: Option<PathBuf>,
    dnd_until: Option<String>,
}

#[derive(Deserialize, Default)]
struct RawToggle {
    toggle: Option<Vec<String>>,
    state: Option<String>,
}

impl RawToggle {
    /// The daemon's checks of `[quick] keep_awake` and `night_light` (`check_quick`), word for word:
    /// a blank program, an argument with a NUL, a `state` without a `toggle`, a `state` in no known
    /// form; `key` is `quick.keep_awake` or `quick.night_light`. None when there is no `toggle` (the
    /// tile is hidden).
    fn checked(self, key: &str) -> Result<Option<KeepAwake>, String> {
        let toggle = self.toggle.unwrap_or_default();
        let state = self.state.unwrap_or_default();
        if toggle.first().is_some_and(|p| p.trim().is_empty()) {
            return Err(format!("{key}.toggle: the program is blank"));
        }
        if toggle.iter().any(|a| a.contains('\0')) {
            return Err(format!("{key}.toggle: an argument holds a NUL"));
        }
        if toggle.is_empty() && !state.is_empty() {
            return Err(format!("{key}.state without a toggle (the row shows only with one)"));
        }
        state_form(&state).map_err(|m| format!("{key}.state: {m}"))?;
        Ok((!toggle.is_empty()).then_some(KeepAwake { toggle, state }))
    }
}

/// A directory key: the given path, which must be absolute (the daemon's word), else the default.
fn absolute(key: &str, given: Option<PathBuf>, default: PathBuf) -> Result<PathBuf, String> {
    match given {
        None => Ok(default),
        Some(p) if p.is_absolute() => Ok(p),
        Some(_) => Err(format!("{key} must be an absolute path")),
    }
}

impl SessionCommands {
    /// From bar.toml's text: a key that is absent keeps its default, one that is given (even
    /// empty) is kept as is. Unreadable or invalid text is an error, and `load` falls back on the
    /// defaults, like the daemon's own fallback: a `keep_awake` or `night_light` the daemon's
    /// `check_quick` refuses, a `kbd_backlight_dir` or `rfkill_dir` that is not absolute, a
    /// `dnd_until` that is not a local time, a `[power]` that `check_power` refuses.
    pub fn from_text(s: &str) -> Result<SessionCommands, String> {
        let raw: RawFile = toml::from_str(s).map_err(|e| e.message().to_string())?;
        let q = raw.quick.unwrap_or_default();
        let d = SessionCommands::default();
        Ok(SessionCommands {
            lock: q.lock.unwrap_or(d.lock),
            logout: q.logout.unwrap_or(d.logout),
            reboot: q.reboot.unwrap_or(d.reboot),
            poweroff: q.poweroff.unwrap_or(d.poweroff),
            keep_awake: q.keep_awake.map(|t| t.checked("quick.keep_awake")).transpose()?.flatten(),
            night_light: q.night_light.map(|t| t.checked("quick.night_light")).transpose()?.flatten(),
            kbd_backlight: q.kbd_backlight.unwrap_or(d.kbd_backlight),
            kbd_backlight_dir: absolute("quick.kbd_backlight_dir", q.kbd_backlight_dir, d.kbd_backlight_dir)?,
            airplane: q.airplane.unwrap_or(d.airplane),
            rfkill_dir: absolute("quick.rfkill_dir", q.rfkill_dir, d.rfkill_dir)?,
            dnd_until: match q.dnd_until {
                None => d.dnd_until,
                Some(t) => {
                    parse_clock(&t).ok_or_else(|| format!("quick.dnd_until: expected a local time HH:MM (0:00 to 23:59), not {t:?}"))?
                }
            },
            power: {
                let p = raw.power.unwrap_or_default();
                check_power(&p)?;
                p
            },
        })
    }

    /// bar.toml at `path`. Absent: the defaults and no message; unreadable or invalid: the
    /// defaults and a message (the bar then runs on its defaults too).
    pub fn load(path: &Path) -> (SessionCommands, Option<String>) {
        match std::fs::read_to_string(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (SessionCommands::default(), None),
            Err(e) => (SessionCommands::default(), Some(format!("bar.toml unreadable: {e}"))),
            Ok(s) => match SessionCommands::from_text(&s) {
                Ok(c) => (c, None),
                Err(m) => (SessionCommands::default(), Some(format!("bar.toml invalid: {m}"))),
            },
        }
    }

    /// The configured command of `a`.
    fn command(&self, a: PowerAction) -> &[String] {
        match a {
            PowerAction::Lock => &self.lock,
            PowerAction::Logout => &self.logout,
            PowerAction::Reboot => &self.reboot,
            PowerAction::Poweroff => &self.poweroff,
        }
    }

    /// Whether the Power tab offers `a`: when its command has a program (an empty one, or one
    /// whose program is blank, hides the action).
    pub fn shows(&self, a: PowerAction) -> bool {
        self.command(a).first().is_some_and(|p| !p.trim().is_empty())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PowerAction {
    Lock,
    Logout,
    Reboot,
    Poweroff,
}

impl PowerAction {
    pub const ALL: [PowerAction; 4] = [PowerAction::Lock, PowerAction::Logout, PowerAction::Reboot, PowerAction::Poweroff];

    pub fn label(self) -> &'static str {
        match self {
            PowerAction::Lock => "Lock",
            PowerAction::Logout => "Log out",
            PowerAction::Reboot => "Reboot",
            PowerAction::Poweroff => "Power off",
        }
    }

    /// The question asked before the action, in its own words: only Reboot and Power off ask
    /// (the bar's menu and the quick panel ask the same); Lock and Log out run at once.
    pub fn question(self) -> Option<&'static str> {
        match self {
            PowerAction::Reboot => Some("Reboot?"),
            PowerAction::Poweroff => Some("Power off?"),
            _ => None,
        }
    }

    /// Confirmation required: what takes the machine down.
    pub fn needs_confirm(self) -> bool {
        self.question().is_some()
    }
}

pub trait Power: Send + Sync {
    fn perform(&self, a: PowerAction) -> BResult<()>;
    /// The `[[power.entry]]` row at `i` (file order), as the bar's menu runs it.
    fn entry(&self, i: usize) -> BResult<()>;
}

pub struct SessionPower {
    exec: Arc<dyn Executor>,
    commands: SessionCommands,
    /// $XDG_RUNTIME_DIR, where systemd's user manager is looked for (`scope::spawner`).
    runtime_dir: PathBuf,
    /// The directories of $PATH, where the program is looked up before it starts (`scope::spawn_scoped`).
    path_dirs: Vec<PathBuf>,
}

impl SessionPower {
    /// `runtime_dir` is $XDG_RUNTIME_DIR (tests: one that holds no systemd socket), `path_dirs` the
    /// directories of $PATH.
    pub fn new(exec: Arc<dyn Executor>, commands: SessionCommands, runtime_dir: PathBuf, path_dirs: Vec<PathBuf>) -> Self {
        SessionPower { exec, commands, runtime_dir, path_dirs }
    }

    /// `argv` started detached, in its own `systemd-run --user --scope` when systemd's user manager
    /// is reachable: the control center may run in the daemon's managed terminal, and a locker that
    /// lives as long as the lock must outlive a restart of the daemon's control group. A program
    /// not on $PATH is reported (`systemd-run` would start it detached and hide it).
    fn start(&self, argv: &[String]) -> BResult<()> {
        let program = argv.first().map_or("", String::as_str);
        scope::spawn_scoped(&*self.exec, &self.runtime_dir, &self.path_dirs, argv).map_err(|e| exec_error(program, e))
    }
}

impl Power for SessionPower {
    fn perform(&self, a: PowerAction) -> BResult<()> {
        let argv = self.commands.command(a);
        if !self.commands.shows(a) {
            // The tab does not offer it; a stale palette or key still ends in a sentence, not a run.
            return Err(BackendError::NotConfigured(format!("{} is not configured in bar.toml's [quick]", a.label())));
        }
        // Started detached, like the bar starts them: the user's command is not timed (the TUI
        // would kill it after its 2 s limit) and its exit status is not waited for; only a program
        // that cannot start is reported.
        self.start(argv)
    }

    fn entry(&self, i: usize) -> BResult<()> {
        let Some(row) = self.commands.power.entry.get(i) else {
            return Err(BackendError::NotConfigured("no such row in bar.toml's [[power.entry]]".into()));
        };
        // The argv as given, never through a shell, started detached as the menu does; `check_power`
        // already refused an empty `run`.
        self.start(&row.run)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exec::fake::FakeExecutor;

    #[test]
    fn labels() {
        let l: Vec<_> = PowerAction::ALL.iter().map(|a| a.label()).collect();
        assert_eq!(l, vec!["Lock", "Log out", "Reboot", "Power off"]);
    }

    #[test]
    fn only_reboot_and_power_off_ask() {
        let c: Vec<_> = PowerAction::ALL.iter().filter(|a| a.needs_confirm()).copied().collect();
        assert_eq!(c, vec![PowerAction::Reboot, PowerAction::Poweroff]);
    }

    #[test]
    fn questions_use_the_action_words() {
        assert_eq!(PowerAction::Reboot.question(), Some("Reboot?"));
        assert_eq!(PowerAction::Poweroff.question(), Some("Power off?"));
        assert_eq!(PowerAction::Logout.question(), None);
        assert_eq!(PowerAction::Lock.question(), None);
    }

    /// A $PATH directory holding an executable for every program `c` names (the program is looked up
    /// before it starts); the guard removes it.
    fn bin_for(c: &SessionCommands) -> crate::temp_path::TempPath {
        use std::os::unix::fs::PermissionsExt;
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let bin = crate::temp_path::TempPath::dir(&format!("power-bin-{}", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let rows = c.power.entry.iter().map(|e| &e.run);
        for program in
            [&c.lock, &c.logout, &c.reboot, &c.poweroff].into_iter().chain(rows).filter_map(|a| a.first()).filter(|p| !p.trim().is_empty())
        {
            let file = bin.join(program.trim());
            std::fs::write(&file, "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        bin
    }

    fn sp(f: &Arc<FakeExecutor>, c: SessionCommands) -> (SessionPower, crate::temp_path::TempPath) {
        let bin = bin_for(&c);
        (SessionPower::new(f.clone(), c, PathBuf::from("/nonexistent"), vec![bin.to_path_buf()]), bin)
    }

    fn argv(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_defaults_are_neutral_and_log_out_is_absent() {
        let f = Arc::new(FakeExecutor::new());
        for l in ["alpheus-lock", "systemctl reboot", "systemctl poweroff"] {
            f.ok(l, "");
        }
        let (p, _bin) = sp(&f, SessionCommands::default());
        let shown: Vec<_> = PowerAction::ALL.iter().filter(|a| p.commands.shows(**a)).copied().collect();
        assert_eq!(shown, vec![PowerAction::Lock, PowerAction::Reboot, PowerAction::Poweroff]);
        for a in shown {
            p.perform(a).unwrap();
        }
        assert_eq!(f.calls(), vec!["alpheus-lock", "systemctl reboot", "systemctl poweroff"]);
    }

    #[test]
    fn configured_commands_run_as_given() {
        let f = Arc::new(FakeExecutor::new());
        for l in ["screen-lock -f", "session-logout --now", "my-reboot --now", "my-off"] {
            f.ok(l, "");
        }
        let c = SessionCommands {
            lock: argv(&["screen-lock", "-f"]),
            logout: argv(&["session-logout", "--now"]),
            reboot: argv(&["my-reboot", "--now"]),
            poweroff: argv(&["my-off"]),
            ..SessionCommands::default()
        };
        let (p, _bin) = sp(&f, c);
        for a in [PowerAction::Lock, PowerAction::Logout, PowerAction::Reboot, PowerAction::Poweroff] {
            p.perform(a).unwrap();
        }
        assert_eq!(f.calls(), vec!["screen-lock -f", "session-logout --now", "my-reboot --now", "my-off"]);
    }

    /// A user's session command starts like the bar starts it, detached: a log out that outlives
    /// the TUI's 2 s limit must not be killed, and what it exits with is not waited for.
    #[test]
    fn configured_session_commands_are_started_detached_not_run_with_a_limit() {
        let f = Arc::new(FakeExecutor::new());
        // `run` would turn this exit status into a failure; a detached start never sees it.
        f.respond("session-logout --now", Ok(crate::exec::Output::fail(1, "late")));
        f.ok("my-reboot", "");
        f.ok("my-off", "");
        let c = SessionCommands {
            logout: argv(&["session-logout", "--now"]),
            reboot: argv(&["my-reboot"]),
            poweroff: argv(&["my-off"]),
            ..SessionCommands::default()
        };
        let (p, _bin) = sp(&f, c);
        for a in [PowerAction::Logout, PowerAction::Reboot, PowerAction::Poweroff] {
            assert_eq!(p.perform(a), Ok(()), "{a:?}");
        }
    }

    /// Under systemd's user manager the locker runs in its own scope (it outlives the daemon's
    /// control group); without it, bare. The control center's Lock and a user row both.
    #[test]
    fn a_session_command_runs_in_its_own_scope_under_systemd() {
        let dir = crate::temp_path::TempPath::new("power-scope");
        std::fs::create_dir_all(dir.join("systemd")).unwrap();
        let scope = format!("{} ", scope::SYSTEMD_RUN.join(" "));
        let mut c = SessionCommands { lock: argv(&["alpheus-lock"]), ..SessionCommands::default() };
        c.power.entry = vec![crate::config::power_menu::entry::PowerEntryConfig {
            name: "Wipe".into(),
            icon: None,
            run: argv(&["my-wipe", "--now"]),
            confirm: false,
            countdown: None,
        }];
        let bare = Arc::new(FakeExecutor::new());
        bare.ok("alpheus-lock", "");
        bare.ok("my-wipe --now", "");
        let bin = bin_for(&c);
        let p = SessionPower::new(bare.clone(), c.clone(), dir.join("none"), vec![bin.to_path_buf()]);
        p.perform(PowerAction::Lock).unwrap();
        p.entry(0).unwrap();
        assert_eq!(bare.calls(), ["alpheus-lock", "my-wipe --now"]);
        std::fs::write(dir.join("systemd/private"), "").unwrap();
        let scoped = Arc::new(FakeExecutor::new());
        scoped.ok(&format!("{scope}alpheus-lock"), "");
        scoped.ok(&format!("{scope}my-wipe --now"), "");
        let p = SessionPower::new(scoped.clone(), c, dir.to_path_buf(), vec![bin.to_path_buf()]);
        p.perform(PowerAction::Lock).unwrap();
        p.entry(0).unwrap();
        assert_eq!(scoped.calls(), [format!("{scope}alpheus-lock"), format!("{scope}my-wipe --now")]);
    }

    /// `systemd-run` starts the program detached, so a locker that is not installed (a package of its
    /// own) would "succeed" and nothing would lock: it is looked up first and reported, in a scope or not.
    #[test]
    fn a_program_that_is_not_installed_is_reported_and_nothing_is_started() {
        let dir = crate::temp_path::TempPath::dir("power-missing");
        std::fs::create_dir_all(dir.join("systemd")).unwrap();
        std::fs::write(dir.join("systemd/private"), "").unwrap();
        let bin = crate::temp_path::TempPath::dir("power-missing-bin");
        let f = Arc::new(FakeExecutor::new());
        let c = SessionCommands { lock: argv(&["alpheus-lock"]), ..SessionCommands::default() };
        for runtime in [dir.to_path_buf(), dir.join("none")] {
            let p = SessionPower::new(f.clone(), c.clone(), runtime, vec![bin.to_path_buf()]);
            assert_eq!(p.perform(PowerAction::Lock), Err(BackendError::Missing { tool: "alpheus-lock".into() }));
        }
        assert!(f.calls().is_empty(), "{:?}", f.calls());
    }

    #[test]
    fn an_action_that_is_not_configured_says_so() {
        let f = Arc::new(FakeExecutor::new());
        let (p, _bin) = sp(&f, SessionCommands::default());
        assert_eq!(
            p.perform(PowerAction::Logout),
            Err(BackendError::NotConfigured("Log out is not configured in bar.toml's [quick]".into()))
        );
    }

    #[test]
    fn an_empty_or_blank_command_hides_its_action_and_runs_nothing() {
        let f = Arc::new(FakeExecutor::new());
        let c = SessionCommands { lock: vec![], logout: argv(&["  "]), reboot: vec![], poweroff: vec![], ..SessionCommands::default() };
        let (p, _bin) = sp(&f, c);
        for a in [PowerAction::Lock, PowerAction::Logout, PowerAction::Reboot, PowerAction::Poweroff] {
            assert!(!p.commands.shows(a), "{a:?}");
            assert!(p.perform(a).is_err(), "{a:?}");
        }
        assert!(f.calls().is_empty(), "{:?}", f.calls());
    }

    #[test]
    fn bar_toml_quick_commands_are_read_and_the_rest_is_ignored() {
        let text = "modules = [\"clock\"]\n[quick]\nstep = 10\nlock = [\"screen-lock\"]\nlogout = [\"session-logout\", \"--now\"]\nreboot = []\n[quick.keep_awake]\ntoggle = [\"x\"]\n";
        let c = SessionCommands::from_text(text).unwrap();
        let d = SessionCommands::default();
        assert_eq!(c.lock, argv(&["screen-lock"]));
        assert_eq!(c.logout, argv(&["session-logout", "--now"]));
        assert!(c.reboot.is_empty(), "given and empty: kept, hidden");
        assert_eq!(c.poweroff, d.poweroff, "absent: the default");
        assert_eq!(SessionCommands::from_text("height = 22\n").unwrap(), d);
    }

    #[test]
    fn keep_awake_is_read_from_quick() {
        let ka = |t: &str| SessionCommands::from_text(t).unwrap().keep_awake;
        let flag = "file:/run/user/1000/flag";
        assert_eq!(
            ka(&format!("[quick]\nkeep_awake = {{ toggle = [\"my-awake\"], state = \"{flag}\" }}\n")),
            Some(KeepAwake { toggle: argv(&["my-awake"]), state: flag.into() })
        );
        assert_eq!(
            ka("[quick.keep_awake]\ntoggle = [\"my-awake\", \"--now\"]\n"),
            Some(KeepAwake { toggle: argv(&["my-awake", "--now"]), state: String::new() }),
            "no state: unknown"
        );
        assert_eq!(ka("[quick]\nkeep_awake = { toggle = [] }\n"), None, "no toggle: hidden");
        assert_eq!(ka("[quick]\nstep = 5\n"), None, "absent");
    }

    #[test]
    fn a_missing_or_bad_bar_toml_gives_the_defaults() {
        let d = SessionCommands::default();
        let dir = crate::temp_path::TempPath::dir("session-commands");
        assert_eq!(SessionCommands::load(&dir.to_path_buf().join("bar.toml")), (d.clone(), None));
        let bad = dir.to_path_buf().join("bad.toml");
        std::fs::write(&bad, "[quick\n").unwrap();
        let (c, w) = SessionCommands::load(&bad);
        assert_eq!(c, d);
        assert!(w.unwrap().starts_with("bar.toml invalid"));
        let wrong = dir.to_path_buf().join("wrong.toml");
        std::fs::write(&wrong, "[quick]\nlock = \"screen-lock\"\n").unwrap();
        assert_eq!(SessionCommands::load(&wrong).0, d, "a key of the wrong type: the bar refuses the file too");
        std::fs::write(&wrong, "[quick]\nlock = [\"screen-lock\"]\n").unwrap();
        assert_eq!(SessionCommands::load(&wrong).0.lock, argv(&["screen-lock"]));
    }

    #[test]
    fn an_invalid_keep_awake_is_refused_like_the_daemon_refuses_it() {
        for (text, want) in [
            ("[quick]\nkeep_awake = { toggle = [\" \"] }", "quick.keep_awake.toggle: the program is blank"),
            ("[quick]\nkeep_awake = { toggle = [\"a\", \"b\\u0000\"] }", "quick.keep_awake.toggle: an argument holds a NUL"),
            ("[quick]\nkeep_awake = { state = \"file:/x\" }", "quick.keep_awake.state without a toggle"),
            ("[quick]\nkeep_awake = { toggle = [], state = \"process:x\" }", "quick.keep_awake.state without a toggle"),
            ("[quick]\nkeep_awake = { toggle = [\"a\"], state = \"proc:x\" }", "quick.keep_awake.state: "),
            ("[quick]\nkeep_awake = { toggle = [\"a\"], state = \"file:\" }", "quick.keep_awake.state: "),
        ] {
            let err = SessionCommands::from_text(text).unwrap_err();
            assert!(err.starts_with(want), "{text}: {err}");
        }
    }

    #[test]
    fn an_invalid_keep_awake_falls_back_with_the_invalid_message() {
        let dir = crate::temp_path::TempPath::dir("session-commands-ka");
        let f = dir.to_path_buf().join("bar.toml");
        std::fs::write(&f, "[quick]\nlock = [\"screen-lock\"]\nkeep_awake = { toggle = [\"a\"], state = \"proc:x\" }\n").unwrap();
        let (c, w) = SessionCommands::load(&f);
        assert_eq!(c, SessionCommands::default(), "the bar falls back on its defaults, so does the control center");
        assert!(w.unwrap().starts_with("bar.toml invalid: quick.keep_awake.state: "));
    }

    #[test]
    fn a_valid_keep_awake_is_kept() {
        let c = SessionCommands::from_text("[quick]\nkeep_awake = { toggle = [\"a\"], state = \"process:x\" }").unwrap();
        assert_eq!(c.keep_awake, Some(KeepAwake { toggle: argv(&["a"]), state: "process:x".into() }));
    }

    #[test]
    fn quick_reads_follow_the_daemon() {
        let read = |t: &str| SessionCommands::from_text(t).unwrap();
        let d = SessionCommands::default();
        assert_eq!(d.night_light, None);
        assert!(d.kbd_backlight && d.airplane);
        assert_eq!(d.kbd_backlight_dir, Path::new("/sys/class/leds"));
        assert_eq!(d.rfkill_dir, Path::new("/sys/class/rfkill"));
        assert_eq!(d.dnd_until, (8, 0));
        assert_eq!(read("height = 22\n"), d, "absent keys keep their defaults");
        let nl = read("[quick]\nnight_light = { toggle = [\"my-night\"], state = \"process:gammastep\" }\n").night_light;
        assert_eq!(nl, Some(KeepAwake { toggle: argv(&["my-night"]), state: "process:gammastep".into() }));
        assert_eq!(read("[quick]\nnight_light = { toggle = [] }\n").night_light, None, "no toggle: hidden, as keep_awake");
        assert!(!read("[quick]\nkbd_backlight = false\n").kbd_backlight);
        assert!(!read("[quick]\nairplane = false\n").airplane);
        assert_eq!(read("[quick]\nrfkill_dir = \"/x\"\n").rfkill_dir, Path::new("/x"));
        assert_eq!(read("[quick]\nkbd_backlight_dir = \"/y\"\n").kbd_backlight_dir, Path::new("/y"));
        assert_eq!(read("[quick]\ndnd_until = \"7:30\"\n").dnd_until, (7, 30));
        for (text, key) in [
            ("[quick]\nrfkill_dir = \"rel\"\n", "quick.rfkill_dir"),
            ("[quick]\nkbd_backlight_dir = \"rel\"\n", "quick.kbd_backlight_dir"),
            ("[quick]\ndnd_until = \"24:00\"\n", "quick.dnd_until"),
            ("[quick]\nnight_light = { toggle = [\" \"] }\n", "quick.night_light.toggle: the program is blank"),
            ("[quick]\nnight_light = { state = \"file:/x\" }\n", "quick.night_light.state without a toggle"),
        ] {
            let err = SessionCommands::from_text(text).unwrap_err();
            assert!(err.starts_with(key), "{text:?}: {err}");
        }
    }

    #[test]
    fn power_entries_are_read_in_file_order() {
        let text = "[power]\nbuiltins = false\ncountdown = 5\n[[power.entry]]\nname = \"first\"\nrun = [\"a\"]\n[[power.entry]]\nname = \"second\"\nrun = [\"b\", \"c\"]\nconfirm = true\n";
        let p = SessionCommands::from_text(text).unwrap().power;
        assert!(!p.builtins);
        assert_eq!(p.countdown, 5);
        assert_eq!(p.entry[0].name, "first");
        assert_eq!(p.entry[1].name, "second");
        assert!(p.entry[1].confirm && !p.entry[0].confirm);
        assert_eq!(SessionCommands::default().power, PowerConfig::default());
        let err = SessionCommands::from_text("[[power.entry]]\nname = \"x\"\nrun = []\n").unwrap_err();
        assert!(err.starts_with("power.entry"), "{err}");
    }
}
