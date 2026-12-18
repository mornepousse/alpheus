//! The worker thread: the one place that runs the backends (`wpctl`, `nmcli`, the daemon's socket,
//! `systemctl` and the rest) while the program is up. Closing is the exception: `run.rs`'s
//! `revert_on_close` asks the daemon to revert an open display trial itself, once the loop is over.
//!
//! The `App` sends `Request`s (read these domains, do this action, make this Diag read) down a
//! channel and gets `Update`s back on another. The thread takes what has piled up, merges it
//! (`coalesce`), runs each request in turn and answers each one as soon as it is done (a refresh
//! streams one `Update` per domain, each as soon as that domain is read). A slow tool
//! (killed after up to 2 s, `run.rs`'s `TOOL_TIMEOUT`) therefore never freezes the screen. The
//! functions that do the reading and the acting (`fetch_with`, `diag_fetch`, `perform`) are plain
//! functions over `Backends`, so the tests call them with fake backends and no thread.
//!
//! Never:
//! - touch the `App`: it only sends `Update`s, so the `App` stays a plain value;
//! - read the process's environment on its own: the health checks read the `Env` they are given
//!   (`run.rs` gives the process's own; everywhere else it is empty, so a test never finds the
//!   session's compositor);
//! - leave a counted action without an answer: each action the `App` counts in flight (`Op::domains`
//!   not empty) gets exactly one `Update::Done` or `Update::Superseded`, so that count always
//!   returns to zero. `Op::FailedRefresh` is not counted (its `domains` are empty): the daemon is
//!   poked once per burst and answered by `Update::Poke`, never `Done`.
//!
//! See: docs/features/control-center.md,
//! docs/decisions.md ("The control center reads only the visible tab, and a failed domain waits").

use crate::app::diagnostics::{HealthRead, health};
use crate::app::settings::{self, SettingsAnswer, SettingsOp};
use crate::backends::{
    AudioStatus, BResult, BackendError, Backends, BtDevice, BtStatus, CheckResult, DndState, JournalRead, NetStatus, NodeRef, PokeAnswer,
    PowerAction, Profiles, UnitAction, Volume, VpnProfile, WifiEnterOwned, WifiNetwork,
};
use crate::config::Check;
use crate::diagnostics::analyze::Blame;
use crate::diagnostics::crashes::Crash;
use crate::diagnostics::query::{JournalQuery, Scope};
use crate::diagnostics::show::Restarts;
use crate::diagnostics::units::FailedUnit;
use crate::displays::Plan;
use crate::displays::wire::Snapshot;
use alpheus_common::launcher_ipc::DndEnd;
use alpheus_common::launcher_ipc::NightSet;
use alpheus_common::launcher_ipc::VoiceSet;
use alpheus_common::radios::kbd_backlight::Kbd;
use alpheus_common::radios::rfkill::Airplane;
use alpheus_common::wire::battery::BatteryBody;
use alpheus_common::wire::night::NightBody;
use alpheus_common::wire::settings::SettingsBody;
use alpheus_common::wire::shield::ShieldBody;
use alpheus_common::wire::voice::VoiceBody;
use std::ffi::OsString;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

/// A group of values the worker reads together. A tab lists the domains it shows (`TabSpec::domains`)
/// and only those are read while it is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Domain {
    Volume,
    Brightness,
    Dnd,
    KeepAwake,
    /// The keyboard's backlight (Home), read only when `[quick] kbd_backlight` allows it.
    KbdBacklight,
    /// `[quick] night_light`'s state (Home), read only with a `toggle` configured.
    NightQuick,
    Profiles,
    Network,
    Bluetooth,
    Audio,
    Displays,
    /// The daemon's last battery reading and its charge limit (the Power tab).
    Battery,
    /// The daemon's Shield state and blocked devices.
    Shield,
    /// The daemon's night light state, for the Displays tab.
    NightAuto,
    /// The paired Bluetooth devices.
    Paired,
    /// The airplane mode's switch (Network).
    Airplane,
    /// The saved VPN profiles (Network).
    Vpn,
    /// The Wi-Fi list (Network): read when the tab is shown and after an action, never on its period.
    Wifi,
    /// The Voice tab's settings, asked of the daemon.
    Voice,
    /// The Settings tab's rows (`settings`), read when shown and after a change.
    Settings,
    /// The failed units of both managers.
    Failed,
    /// The session health checks that are cheap enough to repeat.
    Health,
}

impl Domain {
    /// Whether the tab's period reads it again: the Wi-Fi list (one `nmcli` run, and one per saved
    /// profile) and Shield (the daemon's `blocked` command) are read on entering the tab, after an
    /// action and on F5 only.
    pub fn on_period(self) -> bool {
        !matches!(self, Domain::Wifi | Domain::Shield)
    }

    /// Every domain.
    pub const ALL: [Domain; 22] = [
        Domain::Volume,
        Domain::Brightness,
        Domain::Dnd,
        Domain::KeepAwake,
        Domain::KbdBacklight,
        Domain::NightQuick,
        Domain::Profiles,
        Domain::Network,
        Domain::Bluetooth,
        Domain::Audio,
        Domain::Displays,
        Domain::Battery,
        Domain::Shield,
        Domain::NightAuto,
        Domain::Paired,
        Domain::Airplane,
        Domain::Vpn,
        Domain::Wifi,
        Domain::Voice,
        Domain::Settings,
        Domain::Failed,
        Domain::Health,
    ];
}

/// An action that changes something outside alpheus. The worker runs it; `Op::domains` says which
/// reads it makes stale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    SetVolume(NodeRef, u8),
    SetDefault(u32),
    SetBrightness(u8),
    SetWifi(bool),
    SetBluetooth(bool),
    /// Connects or disconnects the paired device at this address.
    BtConnect {
        mac: String,
        on: bool,
    },
    /// Blocks (`true`) or unblocks the three radio types: the quick panel's `rfkill` line.
    SetAirplane(bool),
    /// Brings a VPN profile up or down, by uuid: the panel's `nmcli connection up|down uuid` line.
    Vpn {
        uuid: String,
        up: bool,
    },
    /// Joins, leaves or reconnects a Wi-Fi network: the panel's `nmcli` line for its kind.
    WifiEnter(WifiEnterOwned),
    /// One rescan, asked when the Network tab is shown (never on its period).
    WifiRescan,
    /// Starts the QR program with the panel's line (`share_argv`).
    WifiShare(Vec<String>),
    /// Asks the daemon to open the captive portal's login page.
    PortalLogin,
    SetDnd(bool),
    /// Do not disturb on for a while or until a time (the six durations of Home).
    SetDndUntil(DndEnd),
    /// The keyboard backlight's own level on the LED named.
    SetKbd(String, u8),
    /// Flips a node's mute (`m` on the Sound tab).
    ToggleMute(NodeRef),
    /// Presses `[quick] night_light`'s toggle; `now_on` is the state aimed for.
    ToggleNightLight {
        now_on: bool,
    },
    /// Toggles "Keep awake"; `now_on` is the state aimed for, known at the
    /// time of the action (so the success message doesn't depend on a
    /// stale read arriving in the meantime).
    ToggleKeepAwake {
        now_on: bool,
    },
    SetProfile(String),
    Power(PowerAction),
    /// The Power tab's charge limit button: charge to 100 % once (`true`), or keep the limit.
    BatteryAsk(bool),
    /// A `[[power.entry]]` row of the power menu, by position, run as the menu runs it.
    PowerEntry(usize),
    /// Display setting, tried by the daemon: answered once the compositor
    /// has, its 15 s trial then open there.
    TryDisplays(Plan),
    /// The night light's `auto`, `on` or `off`, asked of the daemon.
    NightSet(NightSet),
    /// Keeps the daemon's trial.
    KeepDisplays,
    /// Reverts the daemon's trial.
    RevertDisplays,
    /// Asks the daemon to switch Shield mode (`shield toggle`); answered once it has started.
    ShieldToggle,
    /// Allows the blocked USB device of this id in the daemon's last listing.
    ShieldAllow(u32),
    /// Restarts or clears a user unit (never a system one: those run in the TUI's own window).
    UnitUser(UnitAction, String),
    /// Saves a reading speed or a voice, or forgets them: asked of the daemon.
    VoiceSet(VoiceSet),
    /// Asks the daemon to read the configured sample with the chosen settings.
    VoiceSample,
    /// A change, a reset or a question about the Settings tab's rows, asked of the daemon.
    Settings(SettingsOp),
    /// Asks the alpheus daemon to re-read its failed-units count; answered by `Update::Poke`.
    FailedRefresh,
    /// Puts the bug report on the clipboard: the text on the copy program's standard input.
    Copy {
        argv: Vec<String>,
        text: String,
    },
}

/// A read of the Diag tab that is not one of the repeated domains.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagRead {
    /// Services restarted at least this many times, of both managers.
    Restarts(u32),
    Crashes,
    BootTime,
    /// The declared health checks.
    Checks(Vec<Check>),
    /// The loaded service units of both managers (the journal's picker).
    ServiceUnits,
    Journal(JournalQuery),
    /// Whether this user can open the system journal's files (once per journal view).
    JournalReadable,
    /// `systemd-analyze blame` and `critical-chain`.
    BootReport,
    /// The bug report, built and redacted (the compositor's name is the Diag tab's health read).
    Report {
        compositor: String,
        restart_loop: u32,
    },
}

/// The answer to a `DiagRead`, of the same shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagResult {
    Restarts { system: BResult<Vec<Restarts>>, user: BResult<Vec<Restarts>> },
    Crashes(BResult<Vec<Crash>>),
    BootTime(BResult<String>),
    Checks(Vec<CheckResult>),
    ServiceUnits(BResult<Vec<(Scope, String)>>),
    Journal(BResult<JournalRead>),
    JournalReadable(bool),
    BootReport { blame: BResult<Vec<Blame>>, chain: BResult<Vec<String>> },
    Report(String),
}

/// What the `App` asks of the worker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Refresh(Vec<Domain>),
    Do(Op),
    Diag(DiagRead),
}

/// What the worker answers: a read, or the end of an action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Update {
    Volume(BResult<Volume>),
    Brightness(BResult<u8>),
    Network(BResult<NetStatus>),
    Bluetooth(BResult<BtStatus>),
    Paired(BResult<Vec<BtDevice>>),
    Dnd(BResult<DndState>),
    KeepAwake(BResult<Option<bool>>),
    Kbd(BResult<Option<Kbd>>),
    NightQuick(BResult<Option<bool>>),
    Profiles(BResult<Profiles>),
    Audio(BResult<AudioStatus>),
    Displays(BResult<Snapshot>),
    Battery(BResult<BatteryBody>),
    Shield(BResult<ShieldBody>),
    NightAuto(BResult<NightBody>),
    Airplane(BResult<Option<Airplane>>),
    Vpn(BResult<Vec<VpnProfile>>),
    Wifi(BResult<Vec<WifiNetwork>>),
    /// Read with the Wi-Fi list (one update more for `Domain::Wifi`).
    Portal(BResult<bool>),
    Voice(Result<VoiceBody, String>),
    Settings(Result<SettingsBody, String>),
    /// The answer of a settings question that has one (`SettingsOp::answers`).
    SettingsAnswer(SettingsOp, Result<SettingsAnswer, String>),
    Failed(Scope, BResult<Vec<FailedUnit>>),
    Health(HealthRead),
    Diag(DiagRead, DiagResult),
    /// The daemon's answer to `Op::FailedRefresh` (which has no `Done`).
    Poke(PokeAnswer),
    Done(Op, BResult<()>),
    /// A setting dropped by coalescing a burst (a more recent change to the
    /// same slider replaced it): each `Request::Do` thus gets exactly one
    /// response, `Done` or `Superseded`.
    Superseded(Op),
}

impl Op {
    /// Domains whose display this action changes (optimistic display):
    /// their reads are ignored while it's in flight.
    pub fn domains(&self) -> &'static [Domain] {
        match self {
            Op::SetVolume(NodeRef::DefaultSink, _) => &[Domain::Volume, Domain::Audio],
            Op::ToggleMute(NodeRef::DefaultSource) => &[Domain::Audio],
            Op::SetVolume(NodeRef::Id(_) | NodeRef::DefaultSource, _) | Op::SetDefault(_) | Op::ToggleMute(_) => {
                &[Domain::Audio, Domain::Volume]
            }
            Op::SetBrightness(_) => &[Domain::Brightness],
            Op::SetWifi(_) => &[Domain::Network],
            Op::SetBluetooth(_) => &[Domain::Bluetooth],
            Op::BtConnect { .. } => &[Domain::Bluetooth, Domain::Paired],
            Op::SetAirplane(_) => &[Domain::Airplane],
            Op::Vpn { .. } => &[Domain::Vpn],
            Op::WifiEnter(_) => &[Domain::Wifi, Domain::Network],
            Op::SetDnd(_) | Op::SetDndUntil(_) => &[Domain::Dnd],
            Op::ToggleKeepAwake { .. } => &[Domain::KeepAwake],
            Op::SetKbd(..) => &[Domain::KbdBacklight],
            Op::ToggleNightLight { .. } => &[Domain::NightQuick],
            Op::SetProfile(_) => &[Domain::Profiles],
            Op::TryDisplays(_) | Op::KeepDisplays | Op::RevertDisplays => &[Domain::Displays],
            Op::BatteryAsk(_) => &[Domain::Battery],
            Op::ShieldToggle | Op::ShieldAllow(_) => &[Domain::Shield],
            Op::NightSet(_) => &[Domain::NightAuto],
            Op::UnitUser(..) => &[Domain::Failed],
            Op::VoiceSet(_) => &[Domain::Voice],
            Op::Settings(_) => &[Domain::Settings],
            Op::Power(_)
            | Op::PowerEntry(_)
            | Op::FailedRefresh
            | Op::Copy { .. }
            | Op::WifiRescan
            | Op::WifiShare(_)
            | Op::PortalLogin
            | Op::VoiceSample => &[],
        }
    }
}

/// The environment the health checks read: the process's own in the real worker (`run.rs`), an
/// empty one everywhere else, so a test never finds (nor connects to) the session's compositor.
pub type Env = Arc<dyn Fn(&str) -> Option<OsString> + Send + Sync>;

/// No variable set at all.
pub fn empty_env() -> Env {
    Arc::new(|_| None)
}

/// What reading `d` gives: one update, two for the failed units (one per manager).
pub fn fetch_all(b: &Backends, d: Domain, var: &dyn Fn(&str) -> Option<OsString>) -> Vec<Update> {
    match d {
        Domain::Wifi => vec![fetch_with(b, d, var), Update::Portal(b.network.portal())],
        Domain::Failed => [Scope::System, Scope::User].into_iter().map(|s| Update::Failed(s, b.diagnostics.failed(s))).collect(),
        d => vec![fetch_with(b, d, var)],
    }
}

/// `fetch_with` over an empty environment.
pub fn fetch(b: &Backends, d: Domain) -> Update {
    fetch_with(b, d, &|_| None)
}

/// One update for a domain that gives one (the failed units' first manager for `Failed`; the
/// worker uses `fetch_all`); `var` is the environment of the health checks.
pub fn fetch_with(b: &Backends, d: Domain, var: &dyn Fn(&str) -> Option<OsString>) -> Update {
    match d {
        Domain::Volume => Update::Volume(b.sound.volume()),
        Domain::Brightness => Update::Brightness(b.brightness.get()),
        Domain::Dnd => Update::Dnd(b.notifications.dnd_state()),
        // A state that cannot be told (no `state` configured) is `None`: the tile shows `·`, never off;
        // the toggle still runs.
        Domain::KeepAwake => Update::KeepAwake(b.energy.keep_awake()),
        Domain::KbdBacklight => Update::Kbd(b.kbd.read()),
        Domain::NightQuick => Update::NightQuick(b.energy.night_light()),
        Domain::Profiles => Update::Profiles(b.energy.profiles()),
        Domain::Network => Update::Network(b.network.status()),
        Domain::Bluetooth => Update::Bluetooth(b.bluetooth.status()),
        Domain::Paired => Update::Paired(b.bluetooth.paired()),
        Domain::Audio => Update::Audio(b.sound.status()),
        Domain::Displays => Update::Displays(b.displays.snapshot().map_err(BackendError::Daemon)),
        Domain::Battery => Update::Battery(b.battery.read().map_err(BackendError::Daemon)),
        Domain::Shield => Update::Shield(b.shield.devices().map_err(BackendError::Daemon)),
        Domain::NightAuto => Update::NightAuto(b.night_light.read().map_err(BackendError::Daemon)),
        Domain::Airplane => Update::Airplane(b.airplane.read()),
        Domain::Vpn => Update::Vpn(b.network.vpn_profiles()),
        Domain::Wifi => Update::Wifi(b.network.wifi_list()),
        Domain::Voice => Update::Voice(b.voice.read()),
        Domain::Settings => Update::Settings(b.settings.list().map_err(|e| e.to_string())),
        Domain::Failed => Update::Failed(Scope::System, b.diagnostics.failed(Scope::System)),
        Domain::Health => Update::Health(health(b, var)),
    }
}

/// A manager's unit names, each tagged with that manager.
fn scoped(scope: Scope, names: BResult<Vec<String>>) -> BResult<Vec<(Scope, String)>> {
    match names {
        Ok(names) => Ok(names.into_iter().map(|name| (scope, name)).collect()),
        Err(e) => Err(e),
    }
}

/// A Diag read, done.
pub fn diag_fetch(b: &Backends, read: &DiagRead) -> DiagResult {
    let d = &*b.diagnostics;
    match read {
        DiagRead::Restarts(t) => DiagResult::Restarts { system: d.restarts(Scope::System, *t), user: d.restarts(Scope::User, *t) },
        DiagRead::Crashes => DiagResult::Crashes(d.crashes()),
        DiagRead::BootTime => DiagResult::BootTime(d.boot_time()),
        DiagRead::Checks(checks) => DiagResult::Checks(checks.iter().map(|c| d.check(c)).collect()),
        DiagRead::ServiceUnits => {
            let system = scoped(Scope::System, d.service_units(Scope::System));
            let user = scoped(Scope::User, d.service_units(Scope::User));
            // One manager failing is not an error while the other answers; both failing gives the
            // system manager's error.
            DiagResult::ServiceUnits(match (system, user) {
                (Ok(mut a), Ok(b)) => {
                    a.extend(b);
                    Ok(a)
                }
                (Ok(a), Err(_)) | (Err(_), Ok(a)) => Ok(a),
                (Err(e), Err(_)) => Err(e),
            })
        }
        DiagRead::Journal(q) => DiagResult::Journal(d.journal(q)),
        DiagRead::JournalReadable => DiagResult::JournalReadable(d.journal_readable()),
        DiagRead::BootReport => DiagResult::BootReport { blame: d.blame(15), chain: d.critical_chain(60) },
        DiagRead::Report { compositor, restart_loop } => DiagResult::Report(d.report(compositor, *restart_loop)),
    }
}

/// The worker's answer to an action: `Done`, except the daemon poke, which says more.
pub fn respond(b: &Backends, op: Op) -> Update {
    match op {
        Op::FailedRefresh => Update::Poke(b.poke.failed_refresh()),
        Op::Settings(op) if op.answers() => {
            let r = settings::ask(&*b.settings, &op).map_err(|e| e.to_string());
            Update::SettingsAnswer(op, r)
        }
        op => {
            let r = perform(b, &op);
            Update::Done(op, r)
        }
    }
}

/// Runs an action through the backends. The answer is what the tool said, as a `BResult`.
pub fn perform(b: &Backends, op: &Op) -> BResult<()> {
    match op {
        Op::SetVolume(n, v) => b.sound.set_volume(*n, *v),
        Op::SetDefault(id) => b.sound.set_default(*id),
        Op::SetBrightness(v) => b.brightness.set(*v),
        Op::SetWifi(on) => b.network.set_wifi(*on),
        Op::SetBluetooth(on) => b.bluetooth.set_power(*on),
        Op::BtConnect { mac, on } => b.bluetooth.set_connected(mac, *on),
        Op::SetAirplane(block) => b.airplane.set(*block),
        Op::Vpn { uuid, up } => b.network.vpn_set(uuid, *up),
        Op::WifiEnter(e) => b.network.wifi_enter(e),
        Op::WifiRescan => b.network.rescan(),
        Op::WifiShare(argv) => b.network.share(argv),
        Op::PortalLogin => b.portal.login().map_err(BackendError::Daemon),
        Op::SetDnd(on) => b.notifications.set_dnd(*on),
        Op::SetDndUntil(end) => b.notifications.set_dnd_end(*end),
        Op::ToggleKeepAwake { .. } => b.energy.toggle_keep_awake(),
        Op::SetKbd(device, level) => b.kbd.set(device, *level),
        Op::ToggleMute(node) => b.sound.toggle_mute(*node),
        Op::ToggleNightLight { .. } => b.energy.toggle_night_light(),
        Op::SetProfile(p) => b.energy.set_profile(p),
        Op::Power(a) => b.power.perform(*a),
        Op::PowerEntry(i) => b.power.entry(*i),
        Op::BatteryAsk(full) => b.battery.ask(*full).map_err(BackendError::Daemon),
        Op::TryDisplays(plan) => b.displays.try_(&plan.steps).map_err(BackendError::Daemon),
        Op::NightSet(to) => b.night_light.set(*to).map_err(BackendError::Daemon),
        Op::KeepDisplays => b.displays.keep().map_err(BackendError::Daemon),
        Op::RevertDisplays => b.displays.revert().map_err(BackendError::Daemon),
        Op::ShieldToggle => b.shield.toggle().map_err(BackendError::Daemon),
        Op::ShieldAllow(id) => b.shield.allow(*id).map_err(BackendError::Daemon),
        Op::UnitUser(a, unit) => b.diagnostics.user_action(*a, unit),
        Op::Copy { argv, text } => b.diagnostics.copy(argv, text),
        Op::VoiceSet(to) => b.voice.set(to).map_err(BackendError::Daemon),
        Op::VoiceSample => b.voice.sample().map_err(BackendError::Daemon),
        Op::Settings(op) => settings::ask(&*b.settings, op).map(drop),
        Op::FailedRefresh => match b.poke.failed_refresh() {
            PokeAnswer::Done => Ok(()),
            PokeAnswer::Unreachable(why) => Err(BackendError::Daemon(why)),
        },
    }
}

/// Merges the requests that piled up while the worker was busy: the last setting per slider (a
/// volume per node, one brightness), a single refresh (the union of the domains) placed after the
/// actions, then the Diag reads, each made once. Also returns the dropped settings, to be
/// announced as `Update::Superseded`. Every other action is kept, in order, and none is merged
/// with another: a toggle pressed twice runs twice. The one exception is `Op::FailedRefresh`,
/// kept once per burst (its answer is an `Update::Poke`, and it is not a counted action).
pub fn coalesce(reqs: Vec<Request>) -> (Vec<Request>, Vec<Op>) {
    let mut superseded: Vec<Op> = Vec::new();
    let mut ops: Vec<Op> = Vec::new();
    let mut refresh: Vec<Domain> = Vec::new();
    let mut diag: Vec<Request> = Vec::new();
    for r in reqs {
        match r {
            // The same read asked twice (F5 pressed twice) is made once.
            Request::Diag(read) => {
                // Only the newest journal read matters: the view has moved on from the older one.
                if matches!(read, DiagRead::Journal(_)) {
                    diag.retain(|d| !matches!(d, Request::Diag(DiagRead::Journal(_))));
                }
                let r = Request::Diag(read);
                if !diag.contains(&r) {
                    diag.push(r);
                }
            }
            Request::Refresh(ds) => {
                for d in ds {
                    if !refresh.contains(&d) {
                        refresh.push(d);
                    }
                }
            }
            // The daemon is poked once per burst, whatever number of actions asked for it.
            Request::Do(Op::FailedRefresh) => {
                if !ops.contains(&Op::FailedRefresh) {
                    ops.push(Op::FailedRefresh);
                }
            }
            Request::Do(op) => {
                // An earlier setting of the same slider is replaced by this one.
                let mut replaced_at = None;
                for (i, earlier) in ops.iter().enumerate() {
                    let same_slider = match (&op, earlier) {
                        (Op::SetVolume(n, _), Op::SetVolume(m, _)) => m == n,
                        (Op::SetBrightness(_), Op::SetBrightness(_)) => true,
                        _ => false,
                    };
                    if same_slider {
                        replaced_at = Some(i);
                        break;
                    }
                }
                if let Some(i) = replaced_at {
                    superseded.push(ops.remove(i)); // at most one: the previous one was already removed
                }
                ops.push(op);
            }
        }
    }
    let mut out: Vec<Request> = ops.into_iter().map(Request::Do).collect();
    if !refresh.is_empty() {
        out.push(Request::Refresh(refresh));
    }
    out.extend(diag);
    (out, superseded)
}

/// Starts the thread over an empty environment (tests); it stops once the request sender is dropped.
pub fn spawn(b: Backends) -> (Sender<Request>, Receiver<Update>) {
    spawn_with(b, empty_env())
}

/// Starts the thread; `env` is what its health checks read. The thread answers each request in
/// the order `coalesce` gives, and ends when the request sender is dropped or the `App` stops
/// listening (a failed send).
pub fn spawn_with(b: Backends, env: Env) -> (Sender<Request>, Receiver<Update>) {
    let (tx_req, rx_req) = mpsc::channel::<Request>();
    let (tx_up, rx_up) = mpsc::channel::<Update>();
    std::thread::spawn(move || {
        while let Ok(first) = rx_req.recv() {
            let mut batch = vec![first];
            while let Ok(r) = rx_req.try_recv() {
                batch.push(r);
            }
            let (reqs, superseded) = coalesce(batch);
            // One response per setting, even a dropped one: the app counts
            // its pending actions and must never stay stuck.
            for op in superseded {
                if tx_up.send(Update::Superseded(op)).is_err() {
                    return;
                }
            }
            for req in reqs {
                let sent = match req {
                    Request::Refresh(ds) => ds.into_iter().flat_map(|d| fetch_all(&b, d, &*env)).all(|u| tx_up.send(u).is_ok()),
                    Request::Do(op) => tx_up.send(respond(&b, op)).is_ok(),
                    Request::Diag(read) => {
                        let result = diag_fetch(&b, &read);
                        tx_up.send(Update::Diag(read, result)).is_ok()
                    }
                };
                if !sent {
                    return; // the app has gone away
                }
            }
        }
    });
    (tx_req, rx_up)
}

#[cfg(test)]
mod tests;
