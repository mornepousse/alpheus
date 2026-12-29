//! The automatic Shield wiring, with the real Shield model and runner and a fake executor: the
//! messages arrive in the order the daemon sees them (the uplink, then the flag's edge, then the
//! command's report).

use crate::features::auto::app::{Ask, AutoApp, Ctx, carry_out};
use crate::features::shield::Step;
use crate::features::shield::app::ShieldApp;
use crate::startup::route::shield::ask_shield;
use alpheus_bar::state::msg::Msg;
use alpheus_common::exec::argv::Argv;
use alpheus_common::exec::captured::Captured;
use alpheus_common::exec::captured::end::CaptureEnd;
use alpheus_common::exec::fake::FakeExecutor;
use alpheus_common::temp_path::TempPath;
use alpheus_config::bar::bar_config::BarConfig;
use alpheus_config::commands::shield_config::ShieldConfig;
use alpheus_shield::auto::order::Order;
use alpheus_shield::shield::run::run_job;
use alpheus_shield::shield::run::shield_mail::ShieldMail;
use alpheus_shield::shield::state::edge::Edge;
use alpheus_shield::shield::state::finish::Finish;
use alpheus_shield::shield::state::flag::read_flag;
use alpheus_sources_dbus::nm::uplink::Uplink;
use std::time::Instant;

const UNTRUSTED: Uplink = Uplink::Wifi { id: 7, trusted: false };
const TRUSTED: Uplink = Uplink::Wifi { id: 8, trusted: true };
const CABLE: Uplink = Uplink::Ethernet { id: 9 };

/// The daemon's side of automatic Shield: the machine, Shield's own model and flag, the executor, and
/// the reports of the commands that ran, delivered when the test says (the loop's mail).
struct Rig {
    auto: AutoApp,
    shield: ShieldApp,
    exec: FakeExecutor,
    mail: Vec<ShieldMail>,
    _dir: TempPath,
}

fn exited(code: i32) -> Captured {
    Captured { stdout: Vec::new(), end: CaptureEnd::Exited(Some(code)) }
}

/// Shield off, `[auto] shield` set, `fake-on` and `fake-off` exiting 0.
fn rig(name: &str) -> Rig {
    let dir = TempPath::dir(&format!("auto-shield-{name}"));
    let shield_config = ShieldConfig {
        flag: dir.join("on").display().to_string(),
        on: Some(Argv::fixed(&["fake-on"])),
        off: Some(Argv::fixed(&["fake-off"])),
        ..Default::default()
    };
    let mut config = BarConfig::default();
    config.auto.shield = Some(alpheus_config::commands::shield_auto::ShieldAuto::default());
    let mut shield = ShieldApp::new(&shield_config).expect("configured");
    shield.model.observe(read_flag(shield.flag()));
    let exec = FakeExecutor::new();
    exec.capture_ok("fake-on", exited(0));
    exec.capture_ok("fake-off", exited(0));
    Rig { auto: AutoApp::new(&config), shield, exec, mail: Vec::new(), _dir: dir }
}

impl Rig {
    /// A reading of the uplink, as `auto_feed` does it.
    fn uplink(&mut self, u: Uplink) {
        let ctx = Ctx { shield: self.shield.model.state(), ..Ctx::default() };
        let orders = self.auto.feed(&Msg::Uplink(u), &ctx);
        self.run(orders);
    }

    /// What `map_auto` does: the orders through `carry_out`, a Shield order through `ask_shield` (the
    /// root's own path) and the runner for the worker it spawns (its report waits for `reported`).
    fn run(&mut self, orders: Vec<Order>) {
        let Rig { auto, shield, exec, mail, .. } = self;
        for on in carry_out(exec, orders, true).into_iter().filter_map(|ask| if let Ask::Shield(on) = ask { Some(on) } else { None }) {
            for step in ask_shield(Some(shield), auto, on).into_iter().flat_map(|out| out.steps()) {
                if let Step::Spawn(job, generation, argv) = step {
                    mail.push(run_job(exec, job, generation, &argv));
                }
            }
        }
    }

    /// The command did its work (or undid it): the flag is there or not, and the daemon reads it.
    fn flag(&mut self, on: bool) {
        let path = self.shield.flag().to_path_buf();
        if on {
            std::fs::write(&path, "").unwrap();
        } else {
            std::fs::remove_file(&path).unwrap();
        }
        let (edge, _) = self.shield.model.flag(read_flag(&path), Instant::now());
        self.tell(edge);
    }

    /// The commands' reports reach the loop (`shield_mail`).
    fn reported(&mut self) {
        for m in std::mem::take(&mut self.mail) {
            if let Some(Finish::SwitchFailed(..)) = self.shield.model.done(m, Instant::now()) {
                self.auto.shield_refused();
            }
        }
        self.tell(None);
    }

    fn tell(&mut self, edge: Option<Edge>) {
        let orders = self.auto.shield_moved(edge.map(|e| e == Edge::On), self.shield.model.state());
        self.run(orders);
    }
}

#[test]
fn an_untrusted_uplink_runs_the_on_command() {
    let mut r = rig("an_untrusted_uplink_runs_the_on_command");
    r.uplink(UNTRUSTED);
    assert_eq!(r.exec.calls(), ["fake-on"]);
    r.uplink(UNTRUSTED);
    r.flag(true);
    r.reported();
    r.uplink(UNTRUSTED);
    assert_eq!(r.exec.calls(), ["fake-on"], "once on that connection");
}

#[test]
fn a_trusted_uplink_after_ours_runs_off() {
    let mut r = rig("a_trusted_uplink_after_ours_runs_off");
    r.uplink(UNTRUSTED);
    r.flag(true);
    r.reported();
    r.uplink(TRUSTED);
    assert_eq!(r.exec.calls(), ["fake-on", "fake-off"]);
    r.flag(false);
    r.reported();
    r.uplink(CABLE);
    assert_eq!(r.exec.calls().len(), 2, "no second off");
}

#[test]
fn a_shield_on_by_hand_is_left_alone_on_a_trusted_uplink() {
    let mut r = rig("a_shield_on_by_hand_is_left_alone_on_a_t");
    r.flag(true);
    r.uplink(TRUSTED);
    r.uplink(CABLE);
    assert!(r.exec.calls().is_empty(), "nothing ordered the flag: not ours");
}

/// The flag's edge comes before the report of the command, so a trusted network that arrives in
/// between meets a held slot: the order is judged again when the report frees it.
#[test]
fn a_trusted_uplink_during_the_on_switch_waits_for_its_report() {
    let mut r = rig("a_trusted_uplink_during_the_on_switch_wa");
    r.uplink(UNTRUSTED);
    r.flag(true);
    r.uplink(CABLE);
    assert_eq!(r.exec.calls(), ["fake-on"], "the slot is held: nothing yet");
    r.reported();
    assert_eq!(r.exec.calls(), ["fake-on", "fake-off"], "judged again once the slot is free");
}

#[test]
fn a_cancelled_prompt_is_not_retried_on_that_connection() {
    let mut r = rig("a_cancelled_prompt_is_not_retried_on_tha");
    r.exec.capture_ok("fake-on", exited(126));
    r.uplink(UNTRUSTED);
    r.reported();
    r.uplink(UNTRUSTED);
    r.reported();
    assert_eq!(r.exec.calls(), ["fake-on"], "the same connection is not asked again");
    r.uplink(Uplink::Wifi { id: 12, trusted: false });
    assert_eq!(r.exec.calls(), ["fake-on", "fake-on"], "a new connection is");
}

#[test]
fn an_unknown_shield_waits_for_the_flag() {
    let mut r = rig("an_unknown_shield_waits_for_the_flag");
    r.shield.model.observe(None);
    r.uplink(UNTRUSTED);
    assert!(r.exec.calls().is_empty(), "the state is unknown: no order");
    r.shield.model.observe(Some(false));
    r.tell(None);
    assert_eq!(r.exec.calls(), ["fake-on"], "judged when the state is known");
}

#[test]
fn no_ssid_is_ever_held_or_shown() {
    use alpheus_sources_dbus::fake::fake_bus::FakeBus;
    use alpheus_sources_dbus::wire::prop::Prop;
    let mut bus = FakeBus::workstation();
    bus.with_wifi();
    let ap = "/org/freedesktop/NetworkManager/AccessPoint/10";
    bus.props_mut(ap, "org.freedesktop.NetworkManager.AccessPoint").0.insert("Ssid".into(), Prop::Bytes(b"Cafe-Libre".to_vec()));
    let uplink = alpheus_sources_dbus::nm::uplink::read(&mut bus, &["Maison-Test".to_string()]).unwrap().unwrap();
    let mut r = rig("no_ssid_is_ever_held_or_shown");
    r.uplink(uplink);
    r.flag(true);
    r.reported();
    let seen = format!("{uplink:?} {:?} {:?} {:?}", Msg::Uplink(uplink), r.auto.shield, r.exec.calls());
    assert!(!seen.contains("Cafe-Libre") && !seen.contains("Maison-Test"), "{seen}");
    assert!(r.exec.calls().iter().all(|c| !c.contains("Libre")), "the hook and the command never see a name");
}

#[test]
fn nothing_is_judged_without_the_key() {
    let mut auto = AutoApp::new(&BarConfig::default());
    assert!(auto.shield_moved(Some(true), Some(true)).is_empty());
    assert!(auto.feed(&Msg::Uplink(UNTRUSTED), &Ctx::default()).is_empty());
}

#[test]
fn with_the_key_the_machine_listens() {
    let mut config = BarConfig::default();
    assert!(AutoApp::new(&config).idle());
    config.auto.shield = Some(alpheus_config::commands::shield_auto::ShieldAuto::default());
    assert!(!AutoApp::new(&config).idle(), "an uplink message must reach the machine");
}
