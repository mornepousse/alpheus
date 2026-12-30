//! The test fixtures of the control center's app: canned backends, a ready app, display profiles.

use super::tabs::home;
use super::*;
use crate::backends::displays::Displays;
use crate::backends::energy::profiles::Profiles;
use crate::backends::notifications::dnd_state::DndState;
use crate::run::worker::update::Update;
use alpheus_ipc::backends::bluetooth::status::BtStatus;
use alpheus_ipc::backends::network::status::NetStatus;
use alpheus_ipc::backends::sound::node::AudioNode;
use alpheus_ipc::backends::sound::status::AudioStatus;
use alpheus_ipc::backends::sound::volume::Volume;
use alpheus_ipc::displays::output::Output;
use alpheus_ipc::displays::step::Step;
use alpheus_ipc::displays::wire::Snapshot;
use alpheus_ipc::displays::wire::status::Status;
use alpheus_ipc::displays::wire::trial_state::TrialState;
use alpheus_ipc::wire::night::NightBody;
use alpheus_ipc::wire::night::state::NightState;
use std::sync::Mutex;

/// The daemon's displays, answered from memory: what the tab asks is recorded.
pub struct FakeDisplays {
    pub snapshot: Mutex<Result<Snapshot, String>>,
    /// The answer to a try, a keep or a revert.
    pub answer: Mutex<Result<(), String>>,
    calls: Mutex<Vec<String>>,
}

impl Default for FakeDisplays {
    fn default() -> Self {
        let snapshot = Snapshot { status: Status::Ready, outputs: alpheus_ipc::displays::testing::machine(), trial: TrialState::None };
        FakeDisplays { snapshot: Mutex::new(Ok(snapshot)), answer: Mutex::new(Ok(())), calls: Mutex::default() }
    }
}

impl FakeDisplays {
    /// "snapshot", "try <output>,<output>", "keep", "revert".
    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    fn call(&self, c: String) -> Result<(), String> {
        self.calls.lock().unwrap().push(c);
        self.answer.lock().unwrap().clone()
    }
}

impl Displays for FakeDisplays {
    fn snapshot(&self) -> Result<Snapshot, String> {
        self.calls.lock().unwrap().push("snapshot".into());
        self.snapshot.lock().unwrap().clone()
    }

    fn try_(&self, steps: &[Step]) -> Result<(), String> {
        self.call(format!("try {}", steps.iter().map(|s| s.output.as_str()).collect::<Vec<_>>().join(",")))
    }

    fn keep(&self) -> Result<(), String> {
        self.call("keep".into())
    }

    fn revert(&self) -> Result<(), String> {
        self.call("revert".into())
    }
}

/// The daemon's snapshot of `outputs`, no trial.
pub fn ready(outputs: Vec<Output>) -> Snapshot {
    Snapshot { status: Status::Ready, outputs, trial: TrialState::None }
}

use alpheus_ipc::backends::bluetooth::device::BtDevice;
use alpheus_ipc::backends::network::connection::Connection;

pub fn app() -> App {
    let session = SessionCommands { keep_awake: Some(home::test_keep_awake()), ..SessionCommands::default() };
    App::with_session(Config::default(), Theme::default(), Keymap::default(), session, Tab::Home, Instant::now())
}

pub fn node(id: u32, name: &str, percent: u8, default: bool) -> AudioNode {
    AudioNode { id, name: name.into(), volume: Volume { percent, muted: false }, default }
}

/// The four `[quick]` commands all set: the Power tab offers its five buttons.
pub fn full_session() -> SessionCommands {
    SessionCommands {
        logout: Some(alpheus_common::exec::argv::Argv::fixed(&["session-logout"])),
        keep_awake: Some(home::test_keep_awake()),
        ..SessionCommands::default()
    }
}

/// Ready data, taken from the machine's recordings, with the five Power buttons.
pub fn ready_app() -> App {
    let mut a = app();
    a.session = full_session();
    a.take_requests();
    a.unanswered = 0; // read and answered: nothing is owed
    a.data = Data {
        volume: Loadable::Ready(Volume { percent: 62, muted: false }),
        brightness: Loadable::Ready(20),
        network: Loadable::Ready(NetStatus {
            wifi_enabled: true,
            active: vec![
                Connection { name: "MON_WIFI_1".into(), kind: "Wi-Fi".into(), device: "wlp0s1f01".into() },
                Connection { name: "Wired connection 1".into(), kind: "Ethernet".into(), device: "enp0s0u1u2i10".into() },
            ],
        }),
        bluetooth: Loadable::Ready(BtStatus {
            powered: true,
            connected: vec![BtDevice { mac: "AA:BB:CC:DD:EE:01".into(), name: "CasqueBT".into() }],
        }),
        dnd: Loadable::Ready(DndState::default()),
        keep_awake: Loadable::Ready(Some(false)),
        kbd: Loadable::Loading,
        night_quick: Loadable::Loading,
        profiles: Loadable::Ready(Profiles {
            active: "balanced".into(),
            available: vec!["performance".into(), "balanced".into(), "power-saver".into()],
        }),
        audio: Loadable::Ready(AudioStatus {
            sinks: vec![node(64, "Dock D6000 Dell", 75, false), node(116, "CasqueBT", 62, true)],
            sources: vec![node(113, "Stereo Microphone", 100, true)],
        }),
        displays: Loadable::Ready(alpheus_ipc::displays::testing::machine()),
        airplane: Loadable::Ready(None),
        vpn: Loadable::Ready(Vec::new()),
        wifi: Loadable::Ready(Vec::new()),
        portal: Loadable::Ready(false),
        battery: Loadable::Ready(alpheus_ipc::wire::battery::BatteryBody::Off),
        // Not configured: the Network tab has no Shield section.
        shield: Loadable::Failed(alpheus_ipc::wire::shield::NOT_CONFIGURED.into()),
        night_auto: Loadable::Ready(NightBody::On { state: NightState::Auto, in_use: false }),
        bt_busy: None,
        paired: Loadable::Ready(vec![
            BtDevice { mac: "00:11:22:33:44:55".into(), name: "Example Mouse".into() },
            BtDevice { mac: "AA:BB:CC:DD:EE:01".into(), name: "CasqueBT".into() },
        ]),
    };
    a.displays.profiles = alpheus_ipc::displays::profiles::parse(PROFILES).unwrap();
    a
}

/// The Diag tab filled with anonymised data: all good, or with problems (a stale environment,
/// failed units of both managers, a loop, a crash). Its reads are taken.
pub fn diag_app(problems: bool) -> App {
    use crate::app::center::tabs::diagnostics::compositor_health::CompositorHealth;
    use crate::app::center::tabs::diagnostics::health_read::HealthRead;
    use crate::app::center::tabs::diagnostics::wayland_health::WaylandHealth;
    use crate::backends::diagnostics::poke_answer::PokeAnswer;
    use crate::diagnostics::crashes::Crash;
    use crate::diagnostics::query::scope::Scope;
    use crate::diagnostics::show::Restarts;
    use crate::diagnostics::units::FailedUnit;
    use crate::run::worker::diag_read::DiagRead;
    use crate::run::worker::diag_result::DiagResult;
    let t = Instant::now();
    let mut a = ready_app();
    a.go_tab(Tab::Diagnostics, t);
    let sock = "/run/user/1000/mango-1.sock";
    let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
    let theirs = if problems { "wayland-0" } else { "wayland-1" };
    a.on_update(
        Update::Health(HealthRead {
            compositor: Some(CompositorHealth { name: "Mango", var: "MANGO_INSTANCE_SIGNATURE", answers: true }),
            wayland: WaylandHealth::Reachable("wayland-1".into()),
            systemd_env: Ok(vec![pair("WAYLAND_DISPLAY", theirs), pair("MANGO_INSTANCE_SIGNATURE", sock)]),
            own_env: vec![pair("WAYLAND_DISPLAY", "wayland-1"), pair("MANGO_INSTANCE_SIGNATURE", sock)],
        }),
        t,
    );
    a.on_update(Update::Poke(PokeAnswer::Done), t);
    let unit = |n: &str, d: &str| FailedUnit {
        unit: n.into(),
        load: "loaded".into(),
        active: "failed".into(),
        sub: "failed".into(),
        description: d.into(),
    };
    let (system, user) = if problems {
        (
            vec![unit("mnt-data.mount", "/mnt/data"), unit("example-sync.service", "Example sync job")],
            vec![unit("example-app.service", "Example app")],
        )
    } else {
        (vec![], vec![])
    };
    a.on_update(Update::Failed(Scope::System, Ok(system)), t);
    a.on_update(Update::Failed(Scope::User, Ok(user)), t);
    let loops = if problems {
        vec![Restarts { unit: "example-sync.service".into(), restarts: 7, active: "activating".into(), sub: "auto-restart".into() }]
    } else {
        vec![]
    };
    let crashes = if problems {
        vec![Crash { time_us: 1_795_183_320_000_000, pid: 4242, signal: 11, core_present: true, exe_name: "example-app".into() }]
    } else {
        vec![]
    };
    let boot = "Startup finished in 18.1s (firmware) + 3.3s (loader) + 0.9s (kernel) + 10.8s (initrd) + 9.8s (userspace) = 42.9s";
    for (read, result) in [
        (DiagRead::Restarts(3), DiagResult::Restarts { system: Ok(vec![]), user: Ok(loops) }),
        (DiagRead::Crashes, DiagResult::Crashes(Ok(crashes))),
        (DiagRead::BootTime, DiagResult::BootTime(Ok(boot.into()))),
    ] {
        a.on_update(Update::Diag(read, result), t);
    }
    a.take_requests();
    a
}

/// Test display profiles (anonymized descriptions from the machine).
pub const PROFILES: &str = r#"
[[profile]]
name = "Laptop seul"
[[profile.display]]
description = "Interne Dalle 0x0001"
mode = "2560x1600@60"
[[profile.display]]
description = "Alpha Modèle 1 SERIE0001"
enabled = false
[[profile.display]]
description = "Bravo Modèle 2 SERIE0002"
enabled = false

[[profile]]
name = "Bureau"
[[profile.display]]
description = "Alpha Modèle 1 SERIE0001"
mode = "1920x1080@60"
[[profile.display]]
description = "Bravo Modèle 2 SERIE0002"
mode = "1920x1080@60"
placement = { relation = "right_of", reference = "Alpha Modèle 1 SERIE0001" }
[[profile.display]]
description = "Interne Dalle 0x0001"
enabled = false
"#;
