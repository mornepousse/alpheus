//! Tests of the battery's object: the alerts held back, and what a battery that is off makes.

use super::*;
use crate::config::{BarConfig, ModuleId};
use crate::features::battery::{Battery, Charge};

fn config_with(modules: &[ModuleId]) -> BarConfig {
    BarConfig { modules: modules.to_vec(), ..BarConfig::default() }
}

#[test]
fn an_alert_held_back_is_given_once_when_the_server_starts() {
    let mut b = BatteryApp::new(&config_with(&[ModuleId::Battery, ModuleId::Notifications]));
    let low = Some(Battery { percent: 8, charge: Charge::Discharging });
    assert_eq!(b.alert(Some(low), false), None, "nobody can show it");
    assert_eq!(b.alert(None, true).map(|a| (a.threshold, a.percent)), Some((10, 8)));
    assert_eq!(b.alert(None, true), None, "once");
}

#[test]
fn a_battery_that_is_off_makes_and_asks_nothing() {
    let mut b = BatteryApp::new(&config_with(&[ModuleId::Clock]));
    let low = Some(Battery { percent: 1, charge: Charge::Discharging });
    assert_eq!(b.alert(Some(low), true), None);
    b.make_tap(None, true);
    assert!(b.tap().is_none() && !b.ask_charge_limit(true), "no key");
    b.make_tap(Some(true), false);
    assert!(b.tap().is_none(), "no quick panel");
}

#[test]
fn the_charge_limit_helper_passes_the_ask_to_the_tap_once_and_does_nothing_without_one() {
    let mut b = BatteryApp::new(&config_with(&[]));
    assert!(!b.ask_charge_limit(true), "the key is not true: no tap, no ask");
    b.make_tap(Some(true), true);
    let tap = b.tap().expect("tap");
    assert_eq!(tap.asks(), 0);
    let mut seen = 0;
    assert!(b.ask_charge_limit(true));
    assert_eq!(tap.asks(), 1);
    assert_eq!(tap.asked_since(&mut seen), Some(true), "the one-shot, as asked");
    assert!(b.ask_charge_limit(false));
    assert_eq!(tap.asked_since(&mut seen), Some(false), "the limit back, as asked");
    assert_eq!(tap.asks(), 2);
}
