//! `Backends`, every backend of the control center, and the system set built on the tools.

use crate::backends::airplane::AirplaneMode;
use crate::backends::airplane::sys::SysAirplane;
use crate::backends::battery::BatteryLimit;
use crate::backends::battery::client::DaemonBattery;
use crate::backends::brightness::Brightness;
use crate::backends::brightness::ctl::BrightnessCtl;
use crate::backends::diagnostics::Diagnostics;
use crate::backends::diagnostics::poke::DaemonPoke;
use crate::backends::diagnostics::socket_poke::SocketPoke;
use crate::backends::diagnostics::systemd::SystemdTools;
use crate::backends::displays::Displays;
use crate::backends::displays::client::DaemonDisplays;
use crate::backends::energy::Energy;
use crate::backends::energy::power_profiles::PowerProfiles;
use crate::backends::env::Env;
use crate::backends::kbd::KbdBacklight;
use crate::backends::kbd::sys::SysKbd;
use crate::backends::night::NightLight;
use crate::backends::night::client::DaemonNightLight;
use crate::backends::notifications::Notifications;
use crate::backends::notifications::client::DaemonDnd;
use crate::backends::portal::Portal;
use crate::backends::portal::client::DaemonPortal;
use crate::backends::power::SessionPower;
use crate::backends::power::perform::Power;
use crate::backends::settings::SettingsControl;
use crate::backends::settings::client::DaemonSettings;
use crate::backends::shield::Shield;
use crate::backends::shield::client::DaemonShield;
use alpheus_common::exec::executor::Executor;
use alpheus_ipc::backends::bluetooth::BluetoothCtl;
use alpheus_ipc::backends::bluetooth::adapter::Bluetooth;
use alpheus_ipc::backends::network::Network;
use alpheus_ipc::backends::network::nm_cli::NmCli;
use alpheus_ipc::backends::power::session_commands::SessionCommands;
use alpheus_ipc::backends::sound::Sound;
use alpheus_ipc::backends::sound::wpctl::WpctlSound;
use std::path::PathBuf;
use std::sync::Arc;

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
            notifications: Arc::new(DaemonDnd::new(
                alpheus_common::paths::state_dir(),
                alpheus_ipc::launcher_ipc::socket::socket_path(&runtime_dir),
            )),
            kbd: Arc::new(SysKbd::new(exec.clone(), session.kbd_backlight_dir.clone(), session.kbd_backlight)),
            power: Arc::new(SessionPower::new(exec.clone(), session, runtime_dir.clone(), path_dirs)),
            displays: Arc::new(DaemonDisplays::new(alpheus_ipc::launcher_ipc::socket::socket_path(&runtime_dir))),
            battery: Arc::new(DaemonBattery::new(alpheus_ipc::launcher_ipc::socket::socket_path(&runtime_dir))),
            night_light: Arc::new(DaemonNightLight::new(alpheus_ipc::launcher_ipc::socket::socket_path(&runtime_dir))),
            shield: Arc::new(DaemonShield::new(alpheus_ipc::launcher_ipc::socket::socket_path(&runtime_dir))),
            settings: Arc::new(DaemonSettings::new(alpheus_ipc::launcher_ipc::socket::socket_path(&runtime_dir))),
            portal: Arc::new(DaemonPortal::new(alpheus_ipc::launcher_ipc::socket::socket_path(&runtime_dir))),
            diagnostics: Arc::new(SystemdTools::new(exec)),
            poke: Arc::new(SocketPoke::new(alpheus_ipc::launcher_ipc::socket::socket_path(&runtime_dir))),
        }
    }

    /// The same for tests: the diagnostics look for the journal under `runtime_dir` (where there
    /// is none) and know no user, host or machine id, so no test reads the machine it runs on.
    /// Never in a binary: the integration tests reach it through the crate's own `testing`
    /// feature (a dev-dependency on itself).
    #[cfg(any(test, feature = "testing"))]
    pub fn system_isolated(exec: Arc<dyn Executor>, runtime_dir: PathBuf) -> Self {
        let mut b = Backends::system(exec.clone(), runtime_dir.clone(), SessionCommands::default(), Arc::new(|_| None));
        b.energy = Arc::new(PowerProfiles::new(exec.clone(), None, runtime_dir.join("no-proc"), Arc::new(|_| None)));
        b.kbd = Arc::new(SysKbd::new(exec.clone(), runtime_dir.join("no-leds"), true));
        b.airplane = Arc::new(SysAirplane::new(exec.clone(), runtime_dir.join("no-rfkill"), true));
        b.notifications =
            Arc::new(DaemonDnd::new(runtime_dir.join("no-state"), alpheus_ipc::launcher_ipc::socket::socket_path(&runtime_dir)));
        b.diagnostics = Arc::new(SystemdTools::for_tests(
            exec,
            vec![runtime_dir.join("no-journal")],
            crate::diagnostics::report::host::HostFacts::default(),
        ));
        b
    }
}
