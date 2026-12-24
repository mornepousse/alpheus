use super::connected::{nothing, poke_the_units, prepare_for_sleep};
use crate::fake::fake_bus::FakeBus;
use crate::fake::step::Step;
use crate::fake::step::signal;
use crate::fake::step::with_names;
use crate::fake::workstation::SYSTEMD_OWNER;
use crate::machine::units;
use crate::machine::units_link;
use crate::machine::units_options::UnitsOptions;
use crate::nm::network;
use crate::session::connected::session;
use crate::session::session_options::SessionOptions;
use crate::session::system_state::SystemState;
use crate::wire::bus::Bus;
use crate::wire::domain::Domain;
use crate::wire::domain_log::DomainLog;
use crate::wire::names::PROPERTIES;
use crate::wire::names::SYSTEMD1;
use crate::wire::outage::Outage;
use crate::wire::outage::outage_of;
use crate::wire::signal::Signal;
use std::io;
use std::time::Instant;
use std::{collections::VecDeque, time::Duration};

// The failed-units count.

/// A session over `domains` with `opts`: the publications, how many times the loop was told the
/// count was read, and the session's end.
pub(super) fn run_units(bus: &mut FakeBus, domains: &[Domain], opts: UnitsOptions) -> (Vec<SystemState>, usize, io::Result<()>) {
    let mut seen = Vec::new();
    let mut told = 0;
    let (tap, bt_tap, vpn_tap, units_tap) = (bus.tap.clone(), bus.bt_tap.clone(), bus.vpn_tap.clone(), bus.units_tap.clone());
    let r = session(
        bus,
        domains,
        &mut DomainLog::default(),
        &tap,
        &bt_tap,
        &vpn_tap,
        &units_tap,
        SessionOptions { units: opts, trusted: None },
        &mut |s| {
            seen.push(s);
            true
        },
        &mut || {
            told += 1;
            true
        },
        None,
    );
    (seen, told, r)
}

pub(super) fn opts(subscribe: bool, piggyback_secs: u64) -> UnitsOptions {
    UnitsOptions { subscribe, piggyback: Duration::from_secs(piggyback_secs) }
}

const MANAGER_CHANGED: fn() -> Signal =
    || with_names(signal(units::PATH, PROPERTIES, "PropertiesChanged", Some(units::MANAGER)), &["NFailedUnits"]);

fn battery_wakes() -> Signal {
    with_names(signal("/org/freedesktop/UPower/devices/DisplayDevice", PROPERTIES, "PropertiesChanged", None), &["Percentage"])
}

fn systemd_owner_changes() -> Signal {
    signal("/org/freedesktop/DBus", "org.freedesktop.DBus", "NameOwnerChanged", Some(SYSTEMD1))
}

#[test]
fn units_read_never_gets_all() {
    let mut bus = FakeBus::empty();
    bus.with_systemd(3);
    assert_eq!(units::read(&mut bus).unwrap(), Some(3));
    assert_eq!(
        bus.calls,
        [format!("GetNameOwner {SYSTEMD1}"), format!("Get {SYSTEMD_OWNER} {} {} NFailedUnits", units::PATH, units::MANAGER),],
        "one property through the owner's unique name: the Manager's GetAll carries its Environment"
    );
    assert!(bus.calls.iter().all(|c| !c.starts_with("GetAll")));
}

#[test]
fn no_systemd_owner_is_none() {
    let mut bus = FakeBus::empty();
    assert_eq!(units::read(&mut bus).unwrap(), None);
    assert_eq!(bus.calls, [format!("GetNameOwner {SYSTEMD1}")], "nothing called on a name nobody owns");
}

#[test]
fn piggyback_rule() {
    let t0 = Instant::now();
    let interval = Duration::from_secs(60);
    assert!(units::should_piggyback(None, t0, interval), "never read: read");
    assert!(!units::should_piggyback(Some(t0), (t0 + interval).checked_sub(Duration::from_secs(1)).unwrap(), interval));
    assert!(units::should_piggyback(Some(t0), t0 + interval, interval));
    assert!(!units::should_piggyback(Some(t0 + interval), t0, interval), "a clock that went back: not due");
}

#[test]
fn the_manager_signal_maps_to_units() {
    assert_eq!(MANAGER_CHANGED().domain(), Some(Domain::Units));
    assert_eq!(systemd_owner_changes().domain(), Some(Domain::Units));
    let other = with_names(signal(units::PATH, PROPERTIES, "PropertiesChanged", Some(units::MANAGER)), &["SystemState"]);
    assert_eq!(other.domain(), None, "only NFailedUnits emits a change; anything else is not ours");
}

#[test]
fn the_first_read_is_published_and_the_loop_told() {
    let mut bus = FakeBus::empty();
    bus.with_systemd(2);
    let (seen, told, r) = run_units(&mut bus, &[Domain::Units], opts(true, 60));
    assert!(r.is_err(), "the scripted bus ends");
    assert_eq!(seen[0].units, Some(2));
    assert_eq!(told, 1);
    // No systemd1 on the bus: unknown, and the loop told all the same (the read succeeded).
    let mut bus = FakeBus::empty();
    let (seen, told, _) = run_units(&mut bus, &[Domain::Units], opts(true, 60));
    assert_eq!((seen[0].units, told), (None, 1));
    assert_eq!(bus.subscribes(), 0, "nothing to subscribe to");
}

#[test]
fn subscribes_unless_turned_off() {
    let mut bus = FakeBus::empty();
    bus.with_systemd(1);
    let _ = run_units(&mut bus, &[Domain::Units], opts(true, 60));
    assert_eq!(bus.subscribes(), 1, "once, after the first read: {:?}", bus.calls);
    let order: Vec<&str> = bus.calls.iter().map(|c| c.split(' ').next().unwrap()).collect();
    assert_eq!(order, ["GetNameOwner", "Get", "GetNameOwner", "Subscribe"]);
    assert!(bus.calls.last().unwrap().contains(SYSTEMD_OWNER), "to the owner's unique name");
    let mut bus = FakeBus::empty();
    bus.with_systemd(1);
    let _ = run_units(&mut bus, &[Domain::Units], opts(false, 60));
    assert_eq!(bus.subscribes(), 0, "[failed] subscribe = false");
    // A count read again does not subscribe again.
    let mut bus = FakeBus::empty();
    bus.with_systemd(1);
    bus.script = VecDeque::from([(MANAGER_CHANGED(), nothing as fn(&mut FakeBus))]);
    let _ = run_units(&mut bus, &[Domain::Units], opts(true, 60));
    assert_eq!((bus.units_gets(), bus.subscribes()), (2, 1));
}

fn five_seconds_pass(b: &mut FakeBus) {
    b.advance(Duration::from_secs(5));
}

fn six_more_seconds_pass(b: &mut FakeBus) {
    b.advance(Duration::from_secs(6));
}

fn a_unit_fails(b: &mut FakeBus) {
    b.n_failed = 4;
}

#[test]
fn a_refused_subscribe_falls_back_to_piggyback() {
    let mut bus = FakeBus::workstation();
    bus.with_systemd(1);
    bus.refuse_subscribe = true;
    let steps: [Step; 3] =
        [(battery_wakes(), five_seconds_pass), (battery_wakes(), a_unit_fails), (battery_wakes(), six_more_seconds_pass)];
    // Each step's change comes just before its signal: 5 s, then a failure at 5 s, then 11 s.
    bus.script = VecDeque::from(steps);
    let (seen, _, _) = run_units(&mut bus, &[Domain::Battery, Domain::Units], opts(true, 10));
    assert_eq!(bus.subscribes(), 1, "refused once, never asked again: {:?}", bus.calls);
    assert_eq!(bus.units_gets(), 2, "a battery signal past the interval reads the count once: {:?}", bus.calls);
    assert_eq!(seen.last().unwrap().units, Some(4), "and it is the new count");
}

/// Another domain's signal reads the unsubscribed count at most once per interval (10 s). Three
/// signals within the interval, one past it, two more after it: at start, then once at 11 s, then
/// once at 22 s. A systemd that times out is not asked again at every wake-up: the failed attempt
/// counts as the last read for the piggyback.
#[test]
fn another_domains_signal_piggybacks_once_per_interval() {
    let wake_and = |pass: fn(&mut FakeBus)| [(battery_wakes(), pass), (battery_wakes(), nothing as fn(&mut FakeBus))];
    let steps: [(bool, Vec<Step>, usize); 2] = [
        (
            false,
            [five_seconds_pass, six_more_seconds_pass, eleven_more].into_iter().flat_map(wake_and).collect(),
            3, // at start, past 10 s, past 10 s again
        ),
        (true, [five_seconds_pass, six_more_seconds_pass].into_iter().flat_map(wake_and).collect(), 2), // at start, then past 10 s
    ];
    for (failing, steps, gets) in steps {
        let mut bus = FakeBus::workstation();
        bus.with_systemd(1);
        if failing {
            bus.failing.insert(units::PATH.into());
        }
        bus.script = VecDeque::from(steps);
        let _ = run_units(&mut bus, &[Domain::Battery, Domain::Units], opts(false, 10));
        assert_eq!(bus.units_gets(), gets, "failing {failing}: {:?}", bus.calls);
    }
}

/// A subscribed count is pushed by systemd, so another domain's wake-up never
/// reads it (the piggyback is the unsubscribed way).
#[test]
fn a_subscribed_count_is_not_piggybacked() {
    let mut bus = FakeBus::workstation();
    bus.with_systemd(1);
    let steps: [Step; 2] = [(battery_wakes(), eleven_more), (battery_wakes(), eleven_more)];
    bus.script = VecDeque::from(steps);
    let _ = run_units(&mut bus, &[Domain::Battery, Domain::Units], opts(true, 10));
    assert_eq!((bus.units_gets(), bus.subscribes()), (1, 1), "only the first read: {:?}", bus.calls);
}

fn eleven_more(b: &mut FakeBus) {
    b.advance(Duration::from_secs(11));
}

#[test]
fn a_piggyback_needs_the_units_domain() {
    let mut bus = FakeBus::workstation();
    bus.with_systemd(1);
    let steps: [Step; 1] = [(battery_wakes(), eleven_more)];
    bus.script = VecDeque::from(steps);
    let _ = run_units(&mut bus, &[Domain::Battery], opts(true, 10));
    assert_eq!((bus.units_gets(), bus.subscribes()), (0, 0), "the count is not asked for: nothing read, nothing subscribed");
    assert!(bus.calls.iter().all(|c| !c.contains(SYSTEMD1) && !c.contains(SYSTEMD_OWNER)), "{:?}", bus.calls);
}

fn systemd_restarts(b: &mut FakeBus) {
    // A `daemon-reexec` or a restart: the same name, another owner with no subscriber.
    b.n_failed = 2;
}

#[test]
fn a_new_systemd_owner_resubscribes() {
    let mut bus = FakeBus::empty();
    bus.with_systemd(1);
    let steps: [Step; 1] = [(systemd_owner_changes(), systemd_restarts)];
    bus.script = VecDeque::from(steps);
    let (seen, told, _) = run_units(&mut bus, &[Domain::Units], opts(true, 60));
    assert_eq!(bus.subscribes(), 2, "once per owner: {:?}", bus.calls);
    assert_eq!(seen.last().unwrap().units, Some(2), "re-read on the new owner");
    assert_eq!(told, 2);
}

fn poked(b: &mut FakeBus) {
    b.n_failed = 5;
    b.units_tap.poke();
}

#[test]
fn a_poke_rereads_units() {
    let mut bus = FakeBus::empty();
    bus.with_systemd(1);
    bus.script = VecDeque::from([(Signal::poke(), poked as fn(&mut FakeBus))]);
    let (seen, told, _) = run_units(&mut bus, &[Domain::Units], opts(false, 60));
    assert_eq!(seen.last().unwrap().units, Some(5));
    assert_eq!((bus.units_gets(), told), (2, 2), "{:?}", bus.calls);
    // A poke of another tap (the panel's) is not a poke of this one.
    let mut bus = FakeBus::empty();
    bus.with_systemd(1);
    bus.script = VecDeque::from([(Signal::poke(), nothing as fn(&mut FakeBus))]);
    let _ = run_units(&mut bus, &[Domain::Units], opts(false, 60));
    assert_eq!(bus.units_gets(), 1, "no word for the count: not read again");
}

#[test]
fn units_read_is_sent_outside_the_compared_state() {
    let mut bus = FakeBus::empty();
    bus.with_systemd(1);
    bus.script = VecDeque::from([(MANAGER_CHANGED(), nothing as fn(&mut FakeBus))]);
    let (seen, told, _) = run_units(&mut bus, &[Domain::Units], opts(false, 60));
    assert_eq!(seen.len(), 1, "the same count twice: one publication");
    assert_eq!(told, 2, "but two reads, two words");
}

fn battery_reads(bus: &FakeBus) -> usize {
    bus.calls.iter().filter(|c| c.starts_with("EnumerateDevices")).count()
}

/// A read error of the count (systemd1 timing out, an odd reply) is the count's alone: unknown for
/// that read, and the session, with the other domains, goes on.
#[test]
fn a_units_read_error_hides_the_count_and_the_session_goes_on() {
    let mut bus = FakeBus::workstation();
    bus.with_systemd(1);
    bus.failing.insert(units::PATH.into());
    let steps: [Step; 2] = [(battery_wakes(), nothing), (Signal::poke(), poke_the_units)];
    bus.script = VecDeque::from(steps);
    let (seen, told, r) = run_units(&mut bus, &[Domain::Battery, Domain::Units], opts(true, 60));
    assert_eq!(seen[0].units, None);
    assert!(seen[0].battery.is_some(), "the other domains are shown: {seen:?}");
    assert_eq!(told, 1, "a read that failed is not a read, but the poke's word still reaches the loop (the user count)");
    assert_eq!(bus.subscribes(), 0);
    // The scripted bus's own end, not the count's outage: both scripted signals were handled.
    let e = r.unwrap_err();
    assert_eq!((e.kind(), outage_of(&e)), (io::ErrorKind::UnexpectedEof, Outage::Bus), "{e}");
    assert_eq!(battery_reads(&bus), 2, "the battery signal was read after the count failed: {:?}", bus.calls);
}

/// The same on a resume and on the count's own signal.
#[test]
fn a_units_read_error_ends_no_session_on_resume_or_its_own_signal() {
    let mut bus = FakeBus::workstation();
    bus.with_systemd(1);
    bus.failing.insert(units::PATH.into());
    let steps: [Step; 3] = [(MANAGER_CHANGED(), nothing), (prepare_for_sleep("false"), nothing), (battery_wakes(), nothing)];
    bus.script = VecDeque::from(steps);
    let (_, told, r) = run_units(&mut bus, &[Domain::Battery, Domain::Units], opts(false, 60));
    assert_eq!(told, 0);
    assert_eq!(outage_of(&r.unwrap_err()), Outage::Bus, "only the scripted end");
    assert_eq!(battery_reads(&bus), 3, "start, the resume, the signal: {:?}", bus.calls);
}

/// The bus itself going away under the count's read stays the whole session's outage.
#[test]
fn the_bus_going_away_under_the_count_ends_the_session() {
    let mut bus = FakeBus::workstation();
    bus.with_systemd(1);
    bus.disconnecting.insert(units::PATH.into());
    bus.script = VecDeque::from([(battery_wakes(), nothing as fn(&mut FakeBus))]);
    let (_, told, r) = run_units(&mut bus, &[Domain::Battery, Domain::Units], opts(true, 60));
    assert_eq!(told, 0);
    assert_eq!(outage_of(&r.unwrap_err()), Outage::Bus);
    assert_eq!(bus.script.len(), 1, "no signal was reached");
}

#[test]
fn another_domains_failure_does_not_stand_for_the_counts_read() {
    // Network fails first, the count's own read fails too: nobody is told.
    let mut bus = FakeBus::workstation();
    bus.with_systemd(1);
    bus.failing.insert(network::PATH.into());
    bus.failing.insert(units::PATH.into());
    let (_, told, _) = run_units(&mut bus, &[Domain::Network, Domain::Units], opts(true, 60));
    assert_eq!(told, 0, "the count was not read: {:?}", bus.calls);
    assert_eq!(bus.subscribes(), 0);
    // The count read fine beside a failed network: told.
    let mut bus = FakeBus::workstation();
    bus.with_systemd(1);
    bus.failing.insert(network::PATH.into());
    let (_, told, _) = run_units(&mut bus, &[Domain::Network, Domain::Units], opts(true, 60));
    assert_eq!(told, 1);
}

#[test]
fn an_already_subscribed_manager_counts_as_subscribed() {
    let mut bus = FakeBus::empty();
    bus.with_systemd(1);
    bus.subscribe_error = Some("org.freedesktop.systemd1.AlreadySubscribed: already");
    let mut link = units_link::UnitsLink::new(opts(true, 60));
    let now = bus.now();
    link.read_done(&mut bus, Some(1), now).unwrap();
    assert!(link.subscribed(), "daemon-reexec keeps our subscription: not a refusal");
    // Any other error is a refusal.
    let mut bus = FakeBus::empty();
    bus.with_systemd(1);
    bus.subscribe_error = Some("org.freedesktop.DBus.Error.AccessDenied: no");
    let mut link = units_link::UnitsLink::new(opts(true, 60));
    let now = bus.now();
    link.read_done(&mut bus, Some(1), now).unwrap();
    assert!(!link.subscribed());
    // And a refused one is not asked again.
    let now = bus.now();
    link.read_done(&mut bus, Some(1), now).unwrap();
    assert_eq!(bus.subscribes(), 1);
}
