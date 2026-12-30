//! Tests of the worker (`run/worker/`): what each domain reads, what each action runs, how a burst
//! is merged, and that the spawned thread answers every request. Fake backends, no real tool.

use crate::backends::diagnostics::poke_answer::PokeAnswer;
use crate::backends::diagnostics::unit_action::UnitAction;
use crate::backends::notifications::dnd_state::DndState;
use crate::backends::set::Backends;
use crate::diagnostics::query::scope::Scope;
use crate::exec::fake::FakeExecutor;
use crate::run::worker::diag_read::DiagRead;
use crate::run::worker::diag_result::DiagResult;
use crate::run::worker::domain::Domain;
use crate::run::worker::env::empty_env;
use crate::run::worker::fetch::{diag_fetch, fetch, fetch_all, fetch_with};
use crate::run::worker::op::Op;
use crate::run::worker::perform::perform;
use crate::run::worker::request::Request;
use crate::run::worker::update::Update;
use crate::run::worker::{coalesce, respond, spawn};
use crate::state::tab::Tab;
use alpheus_common::backends::error::BackendError;
use alpheus_ipc::backends::power::action::PowerAction;
use alpheus_ipc::backends::sound::node_ref::NodeRef;
use alpheus_ipc::displays::plan::Plan;
use alpheus_ipc::displays::wire::Snapshot;
use alpheus_ipc::wire::shield::ShieldBody;
use std::ffi::OsString;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn backends(f: &Arc<FakeExecutor>) -> Backends {
    Backends::system_isolated(f.clone(), std::env::temp_dir().join("alpheus-worker-no-flag"))
}

/// Backends whose Keep awake has the given `state` (a toggle that runs nothing here: the fake answers).
fn with_keep_awake(f: &Arc<FakeExecutor>, state: &str) -> Backends {
    let mut b = backends(f);
    let ka = alpheus_ipc::backends::power::keep_awake::KeepAwake {
        toggle: alpheus_common::exec::argv::Argv::fixed(&["awaketoggle"]),
        state: state.into(),
    };
    b.energy = Arc::new(crate::backends::energy::power_profiles::PowerProfiles::new(
        f.clone(),
        Some(ka),
        std::env::temp_dir().join("alpheus-worker-no-proc"),
        empty_env(),
    ));
    b
}

/// A state that cannot be told reaches the app as unknown, never as off.
#[test]
fn a_keep_awake_state_that_cannot_be_read_is_unknown() {
    let f = Arc::new(FakeExecutor::new());
    let b = with_keep_awake(&f, "");
    assert_eq!(fetch_all(&b, Domain::KeepAwake, &|_| None), vec![Update::KeepAwake(Ok(None))]);
}

#[test]
fn each_tab_asks_for_its_own_domains() {
    assert_eq!(Tab::Home.domains().len(), 9);
    assert_eq!(Tab::Sound.domains(), &[Domain::Audio]);
    assert_eq!(Tab::Displays.domains(), &[Domain::Displays, Domain::NightAuto]);
    assert_eq!(Tab::Diagnostics.domains(), &[Domain::Failed, Domain::Health]);
    assert_eq!(Tab::Power.domains(), &[Domain::Battery]);
    assert_eq!(Tab::Appearance.domains(), &[Domain::Settings], "the daemon says which theme keys are saved");
}

#[test]
fn the_health_read_sees_only_the_environment_it_is_given() {
    let f = Arc::new(FakeExecutor::new());
    let b = backends(&f);
    // Plain `fetch` is an empty environment: no compositor, no Wayland display, whatever the
    // session running the tests has.
    let Update::Health(h) = fetch(&b, Domain::Health) else { panic!("not a health read") };
    assert!(h.compositor.is_none(), "{h:?}");
    assert_eq!(h.wayland, crate::app::center::tabs::diagnostics::wayland_health::WaylandHealth::Unset);
    // A given one is used, and a socket that is not there answers no.
    let env = |k: &str| (k == "SWAYSOCK").then(|| OsString::from("/nonexistent/alpheus-test.sock"));
    let Update::Health(h) = fetch_with(&b, Domain::Health, &env) else { panic!("not a health read") };
    let c = h.compositor.expect("the injected variable is read");
    assert_eq!((c.name, c.answers), ("Sway", false));
}

#[test]
fn the_spawned_worker_reads_an_empty_environment() {
    let f = Arc::new(FakeExecutor::new());
    let (tx, rx) = spawn(backends(&f));
    tx.send(Request::Refresh(vec![Domain::Health])).unwrap();
    let mut got = None;
    for _ in 0..50 {
        if let Ok(Update::Health(h)) = rx.recv_timeout(Duration::from_millis(100)) {
            got = Some(h);
            break;
        }
    }
    assert!(got.expect("a health update").compositor.is_none());
}

#[test]
fn a_fetch_and_an_action_each_answer_once() {
    let f = Arc::new(FakeExecutor::new());
    f.ok("nmcli radio wifi off", "");
    let b = backends(&f);
    assert_eq!(fetch(&b, Domain::Dnd), Update::Dnd(Ok(DndState::default())), "no state file: off, and no command");
    assert_eq!(perform(&b, &Op::SetWifi(false)), Ok(()));
    assert_eq!(f.calls(), vec!["nmcli radio wifi off"]);
}

#[test]
fn a_burst_of_requests_is_coalesced() {
    let (r, dropped) = coalesce(vec![
        Request::Do(Op::SetVolume(NodeRef::DefaultSink, 10)),
        Request::Refresh(vec![Domain::Volume]),
        Request::Do(Op::SetVolume(NodeRef::DefaultSink, 20)),
        Request::Do(Op::SetVolume(NodeRef::Id(64), 30)),
        Request::Do(Op::SetBrightness(5)),
        Request::Do(Op::SetBrightness(9)),
        Request::Refresh(vec![Domain::Volume, Domain::Brightness]),
    ]);
    assert_eq!(
        r,
        vec![
            Request::Do(Op::SetVolume(NodeRef::DefaultSink, 20)),
            Request::Do(Op::SetVolume(NodeRef::Id(64), 30)),
            Request::Do(Op::SetBrightness(9)),
            Request::Refresh(vec![Domain::Volume, Domain::Brightness]),
        ]
    );
    assert_eq!(dropped, vec![Op::SetVolume(NodeRef::DefaultSink, 10), Op::SetBrightness(5)]);
}

#[test]
fn displays_are_read_and_changed_through_the_daemon() {
    use crate::app::center::testing::FakeDisplays;
    use alpheus_ipc::displays::step::Step;
    use alpheus_ipc::displays::wire::status::Status;
    use alpheus_ipc::displays::wire::trial_state::TrialState;
    let f = Arc::new(FakeExecutor::new());
    let fake = Arc::new(FakeDisplays::default());
    let mut b = backends(&f);
    b.displays = fake.clone();
    let snapshot = Snapshot { status: Status::Ready, outputs: alpheus_ipc::displays::testing::machine(), trial: TrialState::None };
    *fake.snapshot.lock().unwrap() = Ok(snapshot.clone());
    assert_eq!(fetch(&b, Domain::Displays), Update::Displays(Ok(snapshot)));
    let plan = Plan { steps: vec![Step { output: "eDP-1".into(), active: None }] };
    assert_eq!(perform(&b, &Op::TryDisplays(plan)), Ok(()));
    assert_eq!(perform(&b, &Op::KeepDisplays), Ok(()));
    assert_eq!(perform(&b, &Op::RevertDisplays), Ok(()));
    assert_eq!(fake.calls(), vec!["snapshot", "try eDP-1", "keep", "revert"]);
    assert!(f.calls().is_empty(), "no command: {:?}", f.calls());
    // The daemon's words become the error, as they are.
    *fake.answer.lock().unwrap() = Err("another change is in progress".into());
    let e = perform(&b, &Op::KeepDisplays).unwrap_err();
    assert_eq!(e.to_string(), "another change is in progress");
}

#[test]
fn display_settings_are_never_coalesced() {
    // A trial then its rollback: both pass, in order.
    let trial = Op::TryDisplays(Plan::default());
    let rollback = Op::RevertDisplays;
    let (r, dropped) = coalesce(vec![Request::Do(trial.clone()), Request::Do(rollback.clone())]);
    assert_eq!(r, vec![Request::Do(trial), Request::Do(rollback)]);
    assert!(dropped.is_empty());
}

#[test]
fn the_failed_units_of_both_managers_and_the_diag_reads_go_through_the_backend() {
    use crate::exec::captured::Captured;
    use crate::exec::captured::end::CaptureEnd;
    let f = Arc::new(FakeExecutor::new());
    let done = |s: &str| Captured { stdout: s.as_bytes().to_vec(), end: CaptureEnd::Exited(Some(0)) };
    f.capture_ok("systemctl list-units --failed --output=json --no-pager", done("[]"));
    f.capture_ok("systemctl --user list-units --failed --output=json --no-pager", done("[]"));
    f.capture_ok("systemd-analyze time --no-pager", done("Startup finished in 42.9s\n"));
    let b = backends(&f);
    assert_eq!(
        fetch_all(&b, Domain::Failed, &|_| None),
        vec![Update::Failed(Scope::System, Ok(vec![])), Update::Failed(Scope::User, Ok(vec![]))],
        "one update per manager"
    );
    assert_eq!(diag_fetch(&b, &DiagRead::BootTime), DiagResult::BootTime(Ok("Startup finished in 42.9s".into())));
    // A read nobody programmed is an error shown in its section, never a panic.
    assert!(matches!(diag_fetch(&b, &DiagRead::Crashes), DiagResult::Crashes(Err(_))));
    assert_eq!(f.calls().len(), 4);
}

/// The journal's unit list tags each unit with its manager, keeps one manager's list when the
/// other fails, and fails only when both do.
#[test]
fn the_unit_list_tags_each_unit_with_its_manager_and_survives_one_failing() {
    use crate::exec::captured::Captured;
    use crate::exec::captured::end::CaptureEnd;
    use crate::exec::error::ExecError;
    let system_cmd = "systemctl list-units --type=service --all --output=json --no-pager";
    let user_cmd = "systemctl --user list-units --type=service --all --output=json --no-pager";
    let one = |name: &str| Captured {
        stdout: format!(r#"[{{"unit":"{name}","load":"loaded","active":"active","sub":"running","description":"x"}}]"#).into_bytes(),
        end: CaptureEnd::Exited(Some(0)),
    };
    let f = Arc::new(FakeExecutor::new());
    f.capture_ok(system_cmd, one("system-one.service"));
    f.capture_ok(user_cmd, one("user-one.service"));
    let b = backends(&f);
    assert_eq!(
        diag_fetch(&b, &DiagRead::ServiceUnits),
        DiagResult::ServiceUnits(Ok(vec![(Scope::System, "system-one.service".into()), (Scope::User, "user-one.service".into())]))
    );
    let f = Arc::new(FakeExecutor::new());
    f.capture_ok(system_cmd, one("system-one.service"));
    f.capture_err(user_cmd, ExecError::Io("boom".into()));
    assert_eq!(
        diag_fetch(&backends(&f), &DiagRead::ServiceUnits),
        DiagResult::ServiceUnits(Ok(vec![(Scope::System, "system-one.service".into())])),
        "the user manager failing leaves the system list"
    );
    let f = Arc::new(FakeExecutor::new());
    f.capture_err(system_cmd, ExecError::Io("boom".into()));
    f.capture_ok(user_cmd, one("user-one.service"));
    assert_eq!(
        diag_fetch(&backends(&f), &DiagRead::ServiceUnits),
        DiagResult::ServiceUnits(Ok(vec![(Scope::User, "user-one.service".into())])),
        "the system manager failing leaves the user list"
    );
    let f = Arc::new(FakeExecutor::new());
    f.capture_err(system_cmd, ExecError::Io("boom".into()));
    f.capture_err(user_cmd, ExecError::Io("boom".into()));
    assert!(matches!(diag_fetch(&backends(&f), &DiagRead::ServiceUnits), DiagResult::ServiceUnits(Err(_))));
}

#[test]
fn a_user_unit_action_goes_through_the_backend_and_a_poke_answers_by_itself() {
    let f = Arc::new(FakeExecutor::new());
    f.ok("systemctl --user --no-block restart -- example-sync.service", "");
    let b = backends(&f);
    let op = Op::UnitUser(UnitAction::Restart, "example-sync.service".into());
    assert_eq!(respond(&b, op.clone()), Update::Done(op, Ok(())));
    assert_eq!(f.calls(), vec!["systemctl --user --no-block restart -- example-sync.service"]);
    assert!(matches!(respond(&b, Op::FailedRefresh), Update::Poke(PokeAnswer::Unreachable(_))), "no daemon wired: unreachable");
}

#[test]
fn a_repeated_diag_read_is_made_once_and_the_order_is_kept() {
    let (r, dropped) = coalesce(vec![
        Request::Diag(DiagRead::Crashes),
        Request::Refresh(vec![Domain::Failed]),
        Request::Diag(DiagRead::BootTime),
        Request::Diag(DiagRead::Crashes),
        Request::Do(Op::FailedRefresh),
        Request::Do(Op::FailedRefresh),
    ]);
    // The actions first, then the tab's main content (the failed units and the health), then
    // the once-reads: what the person looks at arrives before what is below it.
    assert_eq!(
        r,
        vec![
            Request::Do(Op::FailedRefresh),
            Request::Refresh(vec![Domain::Failed]),
            Request::Diag(DiagRead::Crashes),
            Request::Diag(DiagRead::BootTime),
        ],
        "the poke is asked once"
    );
    assert!(dropped.is_empty());
}

#[test]
fn a_newer_journal_read_replaces_a_queued_one() {
    use crate::diagnostics::query::JournalQuery;
    use alpheus_ipc::diagnostics::query::preset::Preset;
    let q = |preset, n| Request::Diag(DiagRead::Journal(JournalQuery::new(preset, n)));
    let (r, dropped) =
        coalesce(vec![q(Preset::Live, 100), Request::Diag(DiagRead::Crashes), q(Preset::ErrorsThisBoot, 200), q(Preset::Live, 300)]);
    assert_eq!(r, vec![Request::Diag(DiagRead::Crashes), q(Preset::Live, 300)], "only the newest journal read is made");
    assert!(dropped.is_empty());
    // Other reads are not touched.
    let (r, _) = coalesce(vec![Request::Diag(DiagRead::Crashes), Request::Diag(DiagRead::BootTime)]);
    assert_eq!(r.len(), 2);
}

#[test]
fn toggles_are_never_coalesced() {
    let (r, dropped) = coalesce(vec![Request::Do(Op::SetWifi(false)), Request::Do(Op::SetWifi(true))]);
    assert_eq!(r.len(), 2);
    assert!(dropped.is_empty());
}

#[test]
fn the_thread_answers_every_request() {
    let f = Arc::new(FakeExecutor::new());
    let (tx, rx) = spawn(backends(&f));
    tx.send(Request::Refresh(vec![Domain::Dnd, Domain::KeepAwake])).unwrap();
    let t = Duration::from_secs(1);
    assert_eq!(rx.recv_timeout(t).unwrap(), Update::Dnd(Ok(DndState::default())));
    assert_eq!(
        rx.recv_timeout(t).unwrap(),
        Update::KeepAwake(Err(BackendError::NotConfigured("Keep awake is not configured in bar.toml's [quick]".into()))),
        "isolated backends have no keep_awake"
    );
    assert_eq!(rx.recv_timeout(t).unwrap(), Update::Answered(1), "the batch's end is told");
    tx.send(Request::Do(Op::SetDnd(true))).unwrap();
    // No daemon listens in the test's runtime directory: the change says so.
    assert_eq!(
        rx.recv_timeout(t).unwrap(),
        Update::Done(Op::SetDnd(true), Err(BackendError::Daemon(alpheus_ipc::backends::daemon::NOT_RUNNING.into())))
    );
    assert_eq!(rx.recv_timeout(t).unwrap(), Update::Answered(1));
}

#[test]
fn each_setting_gets_a_response_even_when_coalesced() {
    // The thread is busy for 200 ms on a slow read: the three settings
    // pile up behind it and form a single burst.
    let f = Arc::new(FakeExecutor::with_delay(Duration::from_millis(200)));
    let (tx, rx) = spawn(backends(&f));
    tx.send(Request::Refresh(vec![Domain::Volume])).unwrap();
    // The call is recorded before the wait: as soon as it shows up, the
    // thread is busy and its current burst already formed.
    let t0 = Instant::now();
    while f.calls().is_empty() {
        assert!(t0.elapsed() < Duration::from_secs(2), "the thread did not start");
        std::thread::yield_now();
    }
    tx.send(Request::Do(Op::SetBrightness(30))).unwrap();
    tx.send(Request::Do(Op::SetBrightness(40))).unwrap();
    tx.send(Request::Do(Op::SetBrightness(50))).unwrap();
    let t = Duration::from_secs(2);
    assert!(matches!(rx.recv_timeout(t).unwrap(), Update::Volume(_)));
    assert_eq!(rx.recv_timeout(t).unwrap(), Update::Answered(1));
    let mut received = Vec::new();
    while received.len() < 3 {
        received.push(rx.recv_timeout(t).expect("one response per setting"));
    }
    let last = received.pop().unwrap();
    assert!(matches!(last, Update::Done(Op::SetBrightness(50), _)), "{last:?}");
    assert_eq!(received, vec![Update::Superseded(Op::SetBrightness(30)), Update::Superseded(Op::SetBrightness(40))]);
    assert_eq!(rx.recv_timeout(t).unwrap(), Update::Answered(3), "the burst counts each request it answered");
}

#[test]
fn domains_touched_by_an_action() {
    assert_eq!(Op::SetWifi(true).domains(), &[Domain::Network]);
    assert_eq!(Op::ToggleKeepAwake { now_on: true }.domains(), &[Domain::KeepAwake]);
    assert!(Op::SetVolume(NodeRef::DefaultSink, 5).domains().contains(&Domain::Audio));
    assert!(Op::SetDefault(64).domains().contains(&Domain::Volume));
    assert!(Op::Power(PowerAction::Lock).domains().is_empty());
    for op in [Op::TryDisplays(Plan::default()), Op::KeepDisplays, Op::RevertDisplays] {
        assert_eq!(op.domains(), &[Domain::Displays]);
    }
}

#[test]
fn spawn_does_not_block_the_caller() {
    let f = Arc::new(FakeExecutor::with_delay(Duration::from_millis(300)));
    let (tx, rx) = spawn(backends(&f));
    let t = Instant::now();
    tx.send(Request::Refresh(Tab::Home.domains().to_vec())).unwrap();
    assert!(t.elapsed() < Duration::from_millis(50));
    // The first domain arrives without waiting for the other six.
    assert!(matches!(rx.recv_timeout(Duration::from_secs(1)).unwrap(), Update::Volume(Err(_))));
}

// ---- Shield (the Network tab's section) ----

/// Backends whose daemon-path Shield is the fake, answering `body`.
fn with_shield(f: &Arc<FakeExecutor>, body: Result<ShieldBody, String>) -> (Backends, Arc<crate::backends::shield::testing::FakeShield>) {
    let fake = Arc::new(crate::backends::shield::testing::FakeShield::new(body));
    let mut b = backends(f);
    b.shield = fake.clone();
    (b, fake)
}

#[test]
fn the_shield_domain_reads_the_daemons_answer_and_its_refusal() {
    use alpheus_ipc::wire::shield::NOT_CONFIGURED;
    let f = Arc::new(FakeExecutor::new());
    let (b, _) = with_shield(&f, Ok(ShieldBody::Off));
    assert_eq!(fetch_with(&b, Domain::Shield, &|_| None), Update::Shield(Ok(ShieldBody::Off)));
    let (b, _) = with_shield(&f, Err(NOT_CONFIGURED.into()));
    let Update::Shield(Err(e)) = fetch_with(&b, Domain::Shield, &|_| None) else { panic!("an error") };
    assert_eq!(e.to_string(), NOT_CONFIGURED, "the daemon's words reach the tab whole");
    assert!(f.calls().is_empty(), "the daemon answers, no tool runs");
}

#[test]
fn the_shield_actions_go_to_the_daemon_only() {
    let f = Arc::new(FakeExecutor::new());
    let (b, fake) = with_shield(&f, Ok(ShieldBody::Off));
    assert!(perform(&b, &Op::ShieldToggle).is_ok());
    assert!(perform(&b, &Op::ShieldAllow(12)).is_ok());
    assert_eq!(*fake.toggled.lock().unwrap(), 1);
    assert_eq!(*fake.allowed.lock().unwrap(), vec![12]);
    assert!(f.calls().is_empty());
    assert_eq!(Op::ShieldToggle.domains(), &[Domain::Shield]);
    assert_eq!(Op::ShieldAllow(1).domains(), &[Domain::Shield]);
}

#[test]
fn the_network_tab_reads_shield_last() {
    assert_eq!(Tab::Network.domains(), &[Domain::Network, Domain::Airplane, Domain::Vpn, Domain::Wifi, Domain::Shield]);
}

#[test]
fn the_night_light_is_read_and_set_through_the_daemon_path() {
    use crate::backends::night::testing::FakeNightLight;
    use alpheus_ipc::launcher_ipc::verbs::night_set::NightSet;
    use alpheus_ipc::wire::night::NightBody;
    use alpheus_ipc::wire::night::state::NightState;
    let f = Arc::new(FakeExecutor::new());
    let mut b = backends(&f);
    let body = NightBody::On { state: NightState::OffUntil(450), in_use: false };
    let fake = Arc::new(FakeNightLight::new(Ok(body)));
    b.night_light = fake.clone();
    assert_eq!(fetch(&b, Domain::NightAuto), Update::NightAuto(Ok(body)));
    assert_eq!(respond(&b, Op::NightSet(NightSet::On)), Update::Done(Op::NightSet(NightSet::On), Ok(())));
    assert_eq!(*fake.set_to.lock().unwrap(), vec![NightSet::On]);
    *fake.body.lock().unwrap() = Err("the alpheus daemon is not running".into());
    assert_eq!(fetch(&b, Domain::NightAuto), Update::NightAuto(Err(BackendError::Daemon("the alpheus daemon is not running".into()))));
    assert_eq!(Op::NightSet(NightSet::Off).domains(), &[Domain::NightAuto]);
    assert!(f.calls().is_empty(), "no tool is run: the daemon path");
}

#[test]
fn the_paired_devices_are_read_and_connected_through_bluetoothctl() {
    let f = Arc::new(FakeExecutor::new());
    f.ok("bluetoothctl devices Paired", "Device 00:11:22:33:44:55 Example Mouse\n");
    f.ok("bluetoothctl connect 00:11:22:33:44:55", "Connection successful\n");
    let b = backends(&f);
    let Update::Paired(Ok(list)) = fetch(&b, Domain::Paired) else { panic!("not a paired read") };
    assert_eq!(list.len(), 1);
    let op = Op::BtConnect { mac: "00:11:22:33:44:55".into(), on: true };
    assert_eq!(respond(&b, op.clone()), Update::Done(op.clone(), Ok(())));
    assert_eq!(op.domains(), &[Domain::Bluetooth, Domain::Paired]);
    assert_eq!(f.calls(), vec!["bluetoothctl devices Paired", "bluetoothctl connect 00:11:22:33:44:55"]);
}

/// What an open Home tab costs: the process spawns of one simulated minute (a tick per second; the
/// fake answers both `nmcli` reads, as a real machine runs them). Before the per-domain periods every
/// domain was read each second (360 spawns a minute); now each command runs as often as its domain's
/// period says. The figures are in `docs/measurements.md`.
#[test]
fn an_open_home_tab_spawns_few_processes_a_minute() {
    let f = Arc::new(FakeExecutor::new());
    f.ok("nmcli -t radio wifi", "enabled\n");
    f.ok("nmcli -t -f NAME,TYPE,DEVICE connection show --active", "");
    let b = backends(&f);
    let mut a = crate::app::center::testing::app();
    let t0 = Instant::now();
    a.take_requests();
    for s in 1..=60u64 {
        a.on_tick(t0 + Duration::from_secs(s));
        for r in a.take_requests() {
            if let Request::Refresh(ds) = r {
                for d in ds {
                    fetch_with(&b, d, &|_| None);
                }
            }
        }
    }
    let calls = f.calls();
    let of = |prog: &str| calls.iter().filter(|c| c.starts_with(prog)).count();
    let counts = [of("wpctl"), of("brightnessctl"), of("nmcli"), of("bluetoothctl"), of("powerprofilesctl")];
    assert_eq!(counts, [60, 30, 24, 12, 6], "wpctl, brightnessctl, nmcli, bluetoothctl, powerprofilesctl: {calls:?}");
    assert_eq!(calls.len(), 132);
}
