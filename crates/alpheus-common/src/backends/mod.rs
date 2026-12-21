//! One interface (trait) per domain; v1 implementation = existing tools
//! called through the injectable executor. A D-Bus backend will be able to
//! replace an implementation without touching `ui`.
//!
//! Never:
//! - talk to a service directly: each domain is a trait, and v1 calls the tool the desktop already
//!   has through the executor, so a D-Bus implementation can replace one without touching the UI;
//! - run a state-changing command in a test: the fake executor answers instead
//!   (AGENTS.md's list).
//!
//! See: docs/ARCHITECTURE.md ("The foundation and the client"), docs/features/control-center.md
//! (the tabs these serve), docs/install.md (the tools each one needs).

use crate::exec::{ExecError, Executor};
use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

pub mod airplane;
pub mod battery;
pub mod bluetooth;
pub mod brightness;
pub mod daemon;
pub mod diagnostics;
pub mod displays;
pub mod energy;
pub mod kbd;
pub mod network;
pub mod night;
pub mod notifications;
pub mod portal;
pub mod power;
pub mod settings;
pub mod shield;
pub mod sound;
pub mod voice;

pub use airplane::{AirplaneMode, SysAirplane};
pub use battery::{BatteryLimit, DaemonBattery};
pub use bluetooth::{Bluetooth, BluetoothCtl, BtDevice, BtStatus};
pub use brightness::{Brightness, BrightnessCtl};
pub use diagnostics::{CheckResult, DaemonPoke, Diagnostics, JournalRead, NoPoke, PokeAnswer, SocketPoke, SystemdTools, UnitAction};
pub use displays::{DaemonDisplays, Displays};
/// What `$VAR` in a configured path expands from: injected by the entry point, never read from the process here.
pub type Env = Arc<dyn Fn(&str) -> Option<OsString> + Send + Sync>;

pub use energy::{Energy, PowerProfiles, Profiles};
pub use kbd::{KbdBacklight, SysKbd};
pub use network::{Connection, Enter, NetStatus, Network, NmCli, VpnProfile, WifiEnterOwned, WifiNetwork, WifiSecurity};
pub use night::{DaemonNightLight, NightLight};
pub use notifications::{DaemonDnd, DndState, Notifications};
pub use portal::{DaemonPortal, Portal};
pub use power::{KeepAwake, Power, PowerAction, SessionCommands, SessionPower};
pub use settings::{DaemonSettings, SettingsControl, Verdict};
pub use shield::{DaemonShield, Shield};
pub use sound::{AudioNode, AudioStatus, NodeRef, Sound, Volume, WpctlSound};
pub use voice::{DaemonVoice, VoiceControl};

/// Failure of a backend, displayed as-is in the relevant tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackendError {
    Missing {
        tool: String,
    },
    Failed {
        tool: String,
        code: Option<i32>,
        stderr: String,
    },
    Unparsable {
        tool: String,
        detail: String,
    },
    Timeout {
        tool: String,
    },
    /// What the alpheus daemon answered, or why it could not be asked: a
    /// sentence shown as it is (displays).
    Daemon(String),
    /// An action the user's configuration leaves out (an empty session command): a sentence
    /// shown as it is.
    NotConfigured(String),
}

impl fmt::Display for BackendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BackendError::Missing { tool } => write!(f, "{tool} not found"),
            BackendError::Timeout { tool } => write!(f, "{tool} is not responding"),
            BackendError::Unparsable { tool, detail } => write!(f, "unreadable output from {tool}: {detail}"),
            BackendError::Daemon(text) | BackendError::NotConfigured(text) => f.write_str(text),
            BackendError::Failed { tool, code, stderr } => {
                let first = stderr.lines().next().unwrap_or("").trim();
                match code {
                    Some(c) => write!(f, "{tool} failed (code {c})")?,
                    None => write!(f, "{tool} failed")?,
                }
                if !first.is_empty() {
                    write!(f, ": {first}")?;
                }
                Ok(())
            }
        }
    }
}

pub type BResult<T> = Result<T, BackendError>;

pub(crate) fn unparsable(tool: &str, detail: impl Into<String>) -> BackendError {
    BackendError::Unparsable { tool: tool.to_string(), detail: detail.into() }
}

fn exec_error(tool: &str, e: ExecError) -> BackendError {
    match e {
        ExecError::NotFound => BackendError::Missing { tool: tool.to_string() },
        ExecError::Timeout => BackendError::Timeout { tool: tool.to_string() },
        ExecError::Io(msg) => BackendError::Failed { tool: tool.to_string(), code: None, stderr: msg },
    }
}

/// Runs a command; anything short of a success becomes a BackendError.
pub(crate) fn run_ok(exec: &dyn Executor, prog: &str, args: &[&str]) -> BResult<String> {
    checked(prog, exec.run(prog, args))
}

/// What `run_ok` makes of an answer.
pub(crate) fn checked(prog: &str, answer: Result<crate::exec::Output, ExecError>) -> BResult<String> {
    match answer {
        Ok(out) if out.success() => Ok(out.stdout),
        Ok(out) => Err(BackendError::Failed { tool: prog.to_string(), code: out.code, stderr: out.stderr }),
        Err(e) => Err(exec_error(prog, e)),
    }
}

/// Launches without waiting (the user's session commands: lock, log out, reboot, power off).
pub(crate) fn spawn_ok(exec: &dyn Executor, prog: &str, args: &[&str]) -> BResult<()> {
    exec.spawn(prog, args).map_err(|e| exec_error(prog, e))
}

/// All backends, shared between the loop and the worker thread.
#[derive(Clone)]
pub struct Backends {
    pub sound: Arc<dyn Sound>,
    pub brightness: Arc<dyn Brightness>,
    pub network: Arc<dyn Network>,
    pub airplane: Arc<dyn AirplaneMode>,
    pub bluetooth: Arc<dyn Bluetooth>,
    pub energy: Arc<dyn Energy>,
    pub notifications: Arc<dyn Notifications>,
    pub kbd: Arc<dyn KbdBacklight>,
    pub power: Arc<dyn Power>,
    pub displays: Arc<dyn Displays>,
    pub battery: Arc<dyn BatteryLimit>,
    pub night_light: Arc<dyn NightLight>,
    pub shield: Arc<dyn Shield>,
    pub voice: Arc<dyn VoiceControl>,
    pub settings: Arc<dyn SettingsControl>,
    pub portal: Arc<dyn Portal>,
    pub diagnostics: Arc<dyn Diagnostics>,
    pub poke: Arc<dyn DaemonPoke>,
}

impl Backends {
    /// v1 backends (command-line tools; the displays through the daemon's
    /// socket in `runtime_dir` = $XDG_RUNTIME_DIR; the session actions run `session`, bar.toml's
    /// `[quick]` commands; `env` expands their `$VAR`s).
    pub fn system(exec: Arc<dyn Executor>, runtime_dir: PathBuf, session: SessionCommands, env: Env) -> Self {
        let path_dirs = env("PATH").map(|p| std::env::split_paths(&p).filter(|d| d.is_absolute()).collect()).unwrap_or_default();
        Backends {
            sound: Arc::new(WpctlSound::new(exec.clone())),
            brightness: Arc::new(BrightnessCtl::new(exec.clone())),
            network: Arc::new(NmCli::new(exec.clone())),
            airplane: Arc::new(SysAirplane::new(exec.clone(), session.rfkill_dir.clone(), session.airplane)),
            bluetooth: Arc::new(BluetoothCtl::new(exec.clone())),
            energy: Arc::new(
                PowerProfiles::new(exec.clone(), session.keep_awake.clone(), PathBuf::from("/proc"), env)
                    .with_night_light(session.night_light.clone()),
            ),
            notifications: Arc::new(DaemonDnd::new(crate::paths::state_dir(), crate::launcher_ipc::socket_path(&runtime_dir))),
            kbd: Arc::new(SysKbd::new(exec.clone(), session.kbd_backlight_dir.clone(), session.kbd_backlight)),
            power: Arc::new(SessionPower::new(exec.clone(), session, runtime_dir.clone(), path_dirs)),
            displays: Arc::new(DaemonDisplays::new(crate::launcher_ipc::socket_path(&runtime_dir))),
            battery: Arc::new(DaemonBattery::new(crate::launcher_ipc::socket_path(&runtime_dir))),
            night_light: Arc::new(DaemonNightLight::new(crate::launcher_ipc::socket_path(&runtime_dir))),
            shield: Arc::new(DaemonShield::new(crate::launcher_ipc::socket_path(&runtime_dir))),
            voice: Arc::new(DaemonVoice::new(crate::launcher_ipc::socket_path(&runtime_dir))),
            settings: Arc::new(DaemonSettings::new(crate::launcher_ipc::socket_path(&runtime_dir))),
            portal: Arc::new(DaemonPortal::new(crate::launcher_ipc::socket_path(&runtime_dir))),
            diagnostics: Arc::new(SystemdTools::new(exec)),
            poke: Arc::new(SocketPoke::new(crate::launcher_ipc::socket_path(&runtime_dir))),
        }
    }

    /// The same for tests: the diagnostics look for the journal under `runtime_dir` (where there
    /// is none) and know no user, host or machine id, so no test reads the machine it runs on.
    #[cfg(any(test, feature = "testing"))]
    pub fn system_isolated(exec: Arc<dyn Executor>, runtime_dir: PathBuf) -> Self {
        let mut b = Backends::system(exec.clone(), runtime_dir.clone(), SessionCommands::default(), Arc::new(|_| None));
        b.energy = Arc::new(PowerProfiles::new(exec.clone(), None, runtime_dir.join("no-proc"), Arc::new(|_| None)));
        b.kbd = Arc::new(SysKbd::new(exec.clone(), runtime_dir.join("no-leds"), true));
        b.airplane = Arc::new(SysAirplane::new(exec.clone(), runtime_dir.join("no-rfkill"), true));
        b.notifications = Arc::new(DaemonDnd::new(runtime_dir.join("no-state"), crate::launcher_ipc::socket_path(&runtime_dir)));
        b.diagnostics =
            Arc::new(SystemdTools::for_tests(exec, vec![runtime_dir.join("no-journal")], crate::diagnostics::report::HostFacts::default()));
        b
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exec::Output;
    use crate::exec::fake::FakeExecutor;

    #[test]
    fn messages_in_english() {
        let m = |e: BackendError| e.to_string();
        assert_eq!(m(BackendError::Missing { tool: "wpctl".into() }), "wpctl not found");
        assert_eq!(m(BackendError::Timeout { tool: "bluetoothctl".into() }), "bluetoothctl is not responding");
        assert_eq!(
            m(BackendError::Failed { tool: "nmcli".into(), code: Some(8), stderr: "Error: boom\nmore".into() }),
            "nmcli failed (code 8): Error: boom"
        );
        assert_eq!(m(BackendError::Failed { tool: "nmcli".into(), code: Some(1), stderr: "".into() }), "nmcli failed (code 1)");
        assert_eq!(m(BackendError::Failed { tool: "nmcli".into(), code: None, stderr: "".into() }), "nmcli failed");
        assert_eq!(m(unparsable("wpctl", "missing section")), "unreadable output from wpctl: missing section");
        assert_eq!(m(BackendError::Daemon("the alpheus daemon is not running".into())), "the alpheus daemon is not running");
        assert_eq!(m(BackendError::NotConfigured("Log out is not configured".into())), "Log out is not configured");
    }

    #[test]
    fn run_ok_converts_failures() {
        let f = FakeExecutor::new();
        f.ok("a ok", "output");
        f.respond("a ko", Ok(Output::fail(2, "bad")));
        f.respond("a slow", Err(ExecError::Timeout));
        f.respond("a io", Err(ExecError::Io("broken pipe".into())));
        assert_eq!(run_ok(&f, "a", &["ok"]), Ok("output".into()));
        assert_eq!(run_ok(&f, "a", &["ko"]), Err(BackendError::Failed { tool: "a".into(), code: Some(2), stderr: "bad".into() }));
        assert_eq!(run_ok(&f, "a", &["slow"]), Err(BackendError::Timeout { tool: "a".into() }));
        assert_eq!(run_ok(&f, "a", &["io"]), Err(BackendError::Failed { tool: "a".into(), code: None, stderr: "broken pipe".into() }));
        assert_eq!(run_ok(&f, "missing", &[]), Err(BackendError::Missing { tool: "missing".into() }));
        assert_eq!(spawn_ok(&f, "missing", &[]), Err(BackendError::Missing { tool: "missing".into() }));
    }

    #[test]
    fn system_wires_each_domain_to_its_tool() {
        let f = Arc::new(FakeExecutor::new());
        let dir = crate::temp_path::TempPath::new("backends-system");
        // The session command's program is looked up on $PATH before it starts.
        let bin = crate::temp_path::TempPath::dir("backends-system-bin");
        std::fs::write(bin.join("systemctl"), "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(bin.join("systemctl"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let path = bin.as_os_str().to_owned();
        let env: Env = Arc::new(move |k| (k == "PATH").then(|| path.clone()));
        let b = Backends::system(f.clone(), dir.to_path_buf(), SessionCommands::default(), env);
        let _ = b.sound.volume();
        let _ = b.brightness.get();
        let _ = b.network.status();
        let _ = b.bluetooth.status();
        let _ = b.energy.profiles();
        let _ = b.power.perform(PowerAction::Poweroff);
        // The displays ask the daemon's socket in the runtime directory, never a command.
        assert_eq!(b.displays.snapshot(), Err(displays::NOT_RUNNING.to_string()));
        let progs: Vec<String> = f.calls().iter().map(|c| c.split(' ').next().unwrap().to_string()).collect();
        assert_eq!(progs, vec!["wpctl", "brightnessctl", "nmcli", "bluetoothctl", "powerprofilesctl", "systemctl"]);
    }
}
