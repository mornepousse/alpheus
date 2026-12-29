//! The keeper inside a session, over the in-memory bus and acting connection (`fake.rs`).

use super::*;
use crate::battery::charge::charging::Charging;
use crate::fake::fake_bus::FakeBus;
use crate::fake::fake_charge_act::FakeChargeAct;
use crate::fake::step::Step;
use crate::fake::step::signal;
use crate::fake::step::with_names;
use crate::fake::workstation::UPOWER_OWNER;
use crate::session::connected::session;
use crate::session::session_options::SessionOptions;
use crate::session::system_state::SystemState;
use crate::session::taps::units_tap::UnitsTap;
use crate::wire::domain::Domain;
use crate::wire::domain_log::DomainLog;
use crate::wire::names::LOGIN1_MANAGER;
use crate::wire::names::PROPERTIES;
use crate::wire::names::UPOWER;
use crate::wire::prop::Prop;
use crate::wire::signal::Signal;
use std::cell::RefCell;
use std::io;

const DEVICE: &str = "org.freedesktop.UPower.Device";
const BAT0: &str = "/org/freedesktop/UPower/devices/battery_BAT0";
const BAT1: &str = "/org/freedesktop/UPower/devices/battery_BAT1";
const AC: &str = "/org/freedesktop/UPower/devices/line_power_AC";
const NEW_OWNER: &str = ":1.99";

thread_local! {
    static LOGGED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn capture(m: &str) {
    LOGGED.with(|l| l.borrow_mut().push(m.to_string()));
}

fn logged() -> Vec<String> {
    LOGGED.with(|l| l.borrow().clone())
}

fn display_changed() -> Signal {
    with_names(signal("/org/freedesktop/UPower/devices/DisplayDevice", PROPERTIES, "PropertiesChanged", None), &["Percentage"])
}

fn limit_is_on(b: &mut FakeBus) {
    b.props_mut(BAT0, DEVICE).0.insert("ChargeThresholdEnabled".into(), Prop::Bool(true));
}

fn limit_is_off(b: &mut FakeBus) {
    b.props_mut(BAT0, DEVICE).0.insert("ChargeThresholdEnabled".into(), Prop::Bool(false));
}

fn both_limits_on(b: &mut FakeBus) {
    for p in [BAT0, BAT1] {
        b.props_mut(p, DEVICE).0.insert("ChargeThresholdEnabled".into(), Prop::Bool(true));
    }
}

fn unplugged(b: &mut FakeBus) {
    b.props_mut(AC, DEVICE).0.insert("Online".into(), Prop::Bool(false));
}

fn new_owner(b: &mut FakeBus) {
    b.owners.insert(UPOWER, NEW_OWNER);
}

fn nothing(_: &mut FakeBus) {}

fn ask_full(b: &mut FakeBus) {
    b.charge_tap.ask(true);
}

fn ask_keep(b: &mut FakeBus) {
    b.charge_tap.ask(false);
}

/// A session over the battery domain with the keeper for `key`; the scripted `steps` after the
/// start. The publications, and the session's end.
fn run_charging(bus: &mut FakeBus, key: Option<bool>, act: &FakeChargeAct, steps: &[Step]) -> Vec<SystemState> {
    let (seen, end) = run_charging_to_its_end(bus, key, act, steps);
    assert_eq!(end.kind(), io::ErrorKind::UnexpectedEof, "the end of the script, not an outage");
    seen
}

/// `run_charging`, with the error the session ended on.
fn run_charging_to_its_end(bus: &mut FakeBus, key: Option<bool>, act: &FakeChargeAct, steps: &[Step]) -> (Vec<SystemState>, io::Error) {
    LOGGED.with(|l| l.borrow_mut().clear());
    bus.script.extend(steps.iter().cloned());
    let mut handle = act.clone();
    let tap = bus.charge_tap.clone();
    let mut charging = Charging { keeper: Keeper::new(key), act: &mut handle, tap: &tap, seen: tap.asks(), log: capture };
    let mut seen = Vec::new();
    let (wifi, bt, vpn) = (bus.tap.clone(), bus.bt_tap.clone(), bus.vpn_tap.clone());
    let r = session(
        bus,
        &[Domain::Battery],
        &mut DomainLog::default(),
        &wifi,
        &bt,
        &vpn,
        &UnitsTap::default(),
        SessionOptions::default(),
        &mut |s| {
            seen.push(s);
            true
        },
        &mut || true,
        Some(&mut charging),
    );
    (seen, r.expect_err("the session's end"))
}

fn limited(s: &SystemState) -> Option<bool> {
    s.battery.as_ref().and_then(|b| b.limit).map(|l| l.limited)
}

/// The keeper's one-shot flag, as it rides with a battery that has a limit.
fn one_shot(s: &SystemState) -> bool {
    s.charge_one_shot && s.battery.as_ref().is_some_and(|b| b.limit.is_some())
}

fn sent(act: &FakeChargeAct) -> Vec<(String, Vec<String>, bool)> {
    act.sent()
}

fn battery_gets(bus: &FakeBus) -> usize {
    bus.calls.iter().filter(|c| c.contains(BAT0)).count()
}

fn bat0() -> Vec<String> {
    vec![BAT0.to_string()]
}

#[test]
fn unset_sends_nothing_on_any_path() {
    let mut bus = FakeBus::workstation();
    let act = FakeChargeAct::default();
    let steps: &[Step] = &[
        (Signal::poke(), ask_full),
        (Signal::poke(), ask_keep),
        (display_changed(), unplugged),
        (signal("/org/freedesktop/DBus", "org.freedesktop.DBus", "NameOwnerChanged", Some(UPOWER)), new_owner),
        (Signal::poke(), nothing),
        (signal("/org/freedesktop/login1", LOGIN1_MANAGER, "PrepareForSleep", Some("false")), nothing),
    ];
    let seen = run_charging(&mut bus, None, &act, steps);
    assert!(sent(&act).is_empty());
    assert!(!seen.iter().any(one_shot));
    assert!(logged().is_empty());
}

#[test]
fn true_at_start_sends_true_once_then_rereads() {
    let mut bus = FakeBus::workstation();
    let act = FakeChargeAct::with_answers(&[true]);
    let steps: &[Step] = &[(Signal::poke(), limit_is_on), (Signal::poke(), nothing)];
    let seen = run_charging(&mut bus, Some(true), &act, steps);
    assert_eq!(sent(&act), [(UPOWER_OWNER.to_string(), bat0(), true)], "one send, to the unique name");
    assert_eq!(limited(&seen[0]), Some(false), "the first state is UPower's as it was");
    assert_eq!(limited(seen.last().expect("a publication")), Some(true), "the row follows the re-read");
    assert_eq!(battery_gets(&bus), 2, "the first read, and one more after the answer; the next poke reads nothing");
}

#[test]
fn the_start_rule_runs_right_after_the_first_publish() {
    let mut bus = FakeBus::workstation();
    let act = FakeChargeAct::default();
    let seen = run_charging(&mut bus, Some(true), &act, &[]);
    assert_eq!(sent(&act), [(UPOWER_OWNER.to_string(), bat0(), true)], "no signal needed");
    assert_eq!(seen.len(), 1, "the bar's first state is not delayed or doubled");
}

#[test]
fn true_with_the_limit_already_on_sends_nothing() {
    let mut bus = FakeBus::workstation();
    limit_is_on(&mut bus);
    let act = FakeChargeAct::default();
    run_charging(&mut bus, Some(true), &act, &[(Signal::poke(), nothing), (display_changed(), nothing)]);
    assert!(sent(&act).is_empty());
}

#[test]
fn the_button_then_unplug_end_to_end() {
    let mut bus = FakeBus::workstation();
    limit_is_on(&mut bus);
    let act = FakeChargeAct::with_answers(&[true, true]);
    let steps: &[Step] = &[
        (Signal::poke(), |b| {
            ask_full(b);
            limit_is_off(b);
        }),
        (Signal::poke(), nothing),
        (display_changed(), unplugged),
        (Signal::poke(), limit_is_on),
        (display_changed(), nothing),
    ];
    let seen = run_charging(&mut bus, Some(true), &act, steps);
    assert_eq!(sent(&act).iter().map(|s| s.2).collect::<Vec<_>>(), [false, true], "the button, then one unplug; the second sends nothing");
    assert!(seen.iter().any(one_shot), "the flag was published while on");
    assert!(!one_shot(seen.last().expect("a publication")), "and gone after the unplug");
    assert!(!one_shot(&seen[0]), "off before the button");
}

#[test]
fn an_unplug_is_seen_at_the_reading_itself() {
    let mut bus = FakeBus::workstation();
    limit_is_on(&mut bus);
    let act = FakeChargeAct::with_answers(&[true]);
    // The script ends on the unplug's own re-read: no later poke to catch it.
    let steps: &[Step] = &[
        (Signal::poke(), |b| {
            ask_full(b);
            limit_is_off(b);
        }),
        (Signal::poke(), nothing),
        (display_changed(), unplugged),
    ];
    run_charging(&mut bus, Some(true), &act, steps);
    assert_eq!(sent(&act).iter().map(|s| s.2).collect::<Vec<_>>(), [false, true]);
}

#[test]
fn two_limitable_batteries_both_get_each_call() {
    let mut bus = FakeBus::workstation();
    bus.with_second_battery();
    let act = FakeChargeAct::with_answers(&[true]);
    run_charging(&mut bus, Some(true), &act, &[(Signal::poke(), both_limits_on)]);
    assert_eq!(sent(&act), [(UPOWER_OWNER.to_string(), vec![BAT0.to_string(), BAT1.to_string()], true)]);
}

#[test]
fn a_refused_call_logs_a_fixed_word_and_shows_the_real_state() {
    let mut bus = FakeBus::workstation();
    let act = FakeChargeAct::with_answers(&[false]);
    let seen = run_charging(&mut bus, Some(true), &act, &[(Signal::poke(), nothing), (Signal::poke(), nothing)]);
    assert_eq!(logged(), ["battery: charge limit refused"]);
    assert_eq!(sent(&act).len(), 1, "never retried");
    assert_eq!(limited(seen.last().expect("a publication")), Some(false), "UPower's real state");
}

#[test]
fn a_failed_reread_after_a_refused_full_charge_still_clears_the_one_shot() {
    let mut bus = FakeBus::workstation();
    limit_is_on(&mut bus);
    let act = FakeChargeAct::with_answers(&[false]);
    let steps: &[Step] = &[
        (Signal::poke(), ask_full),
        (Signal::poke(), |b| {
            b.failing.insert(crate::battery::upower::DISPLAY_DEVICE.into());
        }),
    ];
    let (seen, end) = run_charging_to_its_end(&mut bus, Some(true), &act, steps);
    assert_eq!(end.kind(), io::ErrorKind::Other, "the failed re-read ends the session");
    assert_eq!(logged(), ["battery: charge limit refused"]);
    let last = seen.last().expect("a publication");
    assert!(last.battery.is_none() && !last.charge_one_shot, "the flag is cleared in what is published, though the re-read failed");
}

#[test]
fn a_call_that_cannot_be_sent_is_a_refusal_too() {
    let mut bus = FakeBus::workstation();
    let act = FakeChargeAct::refusing_to_send();
    run_charging(&mut bus, Some(true), &act, &[(Signal::poke(), nothing), (display_changed(), nothing)]);
    assert_eq!(logged(), ["battery: charge limit refused"]);
    assert_eq!(sent(&act).len(), 1, "not retried at the next reading");
}

#[test]
fn an_unplug_while_asleep_restores_on_resume() {
    let mut bus = FakeBus::workstation();
    limit_is_on(&mut bus);
    let act = FakeChargeAct::with_answers(&[true, true]);
    let steps: &[Step] = &[
        (Signal::poke(), |b| {
            ask_full(b);
            limit_is_off(b);
        }),
        (Signal::poke(), nothing),
        (signal("/org/freedesktop/login1", LOGIN1_MANAGER, "PrepareForSleep", Some("false")), unplugged),
    ];
    run_charging(&mut bus, Some(true), &act, steps);
    assert_eq!(sent(&act).iter().map(|s| s.2).collect::<Vec<_>>(), [false, true]);
}

/// The button, then an unplug while asleep whose restore at resume is refused (its answer comes as
/// a poke), then `after`.
fn refused_at_resume(after: &[Step]) -> (FakeChargeAct, Vec<String>) {
    let mut bus = FakeBus::workstation();
    limit_is_on(&mut bus);
    let act = FakeChargeAct::with_answers(&[true, false, false]);
    let mut steps: Vec<Step> = vec![
        (Signal::poke(), |b| {
            ask_full(b);
            limit_is_off(b);
        }),
        (Signal::poke(), nothing),
        (signal("/org/freedesktop/login1", LOGIN1_MANAGER, "PrepareForSleep", Some("false")), unplugged),
        (Signal::poke(), nothing),
    ];
    steps.extend(after.iter().cloned());
    run_charging(&mut bus, Some(true), &act, &steps);
    (act, logged())
}

#[test]
fn a_restore_refused_at_resume_is_not_retried_in_the_turn_of_its_answer() {
    let (act, logged) = refused_at_resume(&[]);
    assert_eq!(sent(&act).iter().map(|s| s.2).collect::<Vec<_>>(), [false, true], "unplugged, yet polkit just said no");
    assert_eq!(logged, ["battery: charge limit refused"]);
}

#[test]
fn a_restore_refused_at_resume_is_tried_once_more_at_the_next_reading() {
    // A percent later: the one more try, refused too; then nothing, however many readings.
    let after: &[Step] =
        &[(display_changed(), nothing), (Signal::poke(), nothing), (display_changed(), nothing), (display_changed(), nothing)];
    let (act, logged) = refused_at_resume(after);
    assert_eq!(sent(&act).iter().map(|s| s.2).collect::<Vec<_>>(), [false, true, true]);
    assert_eq!(logged, ["battery: charge limit refused", "battery: charge limit refused"]);
}

#[test]
fn a_new_upower_owner_reasserts() {
    let mut bus = FakeBus::workstation();
    limit_is_on(&mut bus);
    let act = FakeChargeAct::default();
    let steps: &[Step] = &[(signal("/org/freedesktop/DBus", "org.freedesktop.DBus", "NameOwnerChanged", Some(UPOWER)), |b| {
        new_owner(b);
        limit_is_off(b);
    })];
    run_charging(&mut bus, Some(true), &act, steps);
    assert_eq!(sent(&act), [(NEW_OWNER.to_string(), bat0(), true)], "a new owner: the start rule again, to the new name");
    assert_eq!(act.closes(), 2, "the owner learnt at the start, then the old owner's call dropped for the new one");
}
