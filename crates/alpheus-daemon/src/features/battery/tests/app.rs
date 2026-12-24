//! Tests of the battery's object: the alerts held back, and what a battery that is off makes.

use crate::features::battery::app::*;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_config::bar::{bar_config::BarConfig, module_id::ModuleId};
use alpheus_vocab::power::battery::Battery;
use alpheus_vocab::power::charge::Charge;

fn config_with(modules: &[ModuleId]) -> BarConfig {
    BarConfig { modules: modules.to_vec(), ..BarConfig::default() }
}

#[test]
fn an_alert_held_back_is_given_once_when_the_server_starts() {
    let mut b = BatteryApp::new(&config_with(&[ModuleId::Battery, ModuleId::Notifications]));
    let low = Some(Battery { percent: 8, charge: Charge::Discharging });
    assert_eq!(b.alert(Some(low), false), None, "nobody can show it");
    assert_eq!(b.alert(None, true).map(|a| (a.threshold(), a.percent())), Some((10, 8)));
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

mod center {
    use super::*;
    use alpheus_common::wire::battery::{BatteryBody, decode};
    use alpheus_vocab::power::{battery::Battery, charge::Charge, charge_limit::ChargeLimit, power_state::PowerState};

    fn power(on_mains: bool, one_shot: bool) -> PowerState {
        let limit = ChargeLimit { limited: !one_shot, start: Some(75), end: Some(80), health: Some(87), cycles: Some(277), one_shot };
        PowerState {
            laptop: Some(Battery { percent: 64, charge: Charge::PendingCharge }),
            peripherals: vec![],
            limit: Some(limit),
            on_mains: Some(on_mains),
        }
    }

    /// A battery object with a tap, and the reply to `request`.
    fn ask(power: &PowerState, key: Option<bool>, request: &Request) -> (Reply, u64) {
        let mut b = BatteryApp::new(&config_with(&[]));
        b.make_tap(key, true);
        let reply = answer(&b, Some(power), key, request);
        (reply, b.tap().map_or(0, |t| t.asks()))
    }

    #[test]
    fn the_read_encodes_the_body() {
        let (r, _) = ask(&power(true, false), Some(true), &Request::Battery);
        let Reply::Battery(body) = r else { panic!("{r:?}") };
        assert!(matches!(decode(&body), Ok(BatteryBody::On(i)) if i.can_one_shot));
    }

    #[test]
    fn battery_full_on_mains_asks_the_keeper_once() {
        let (r, asks) = ask(&power(true, false), Some(true), &Request::BatteryAsk(true));
        assert_eq!((r, asks), (Reply::Done, 1));
    }

    #[test]
    fn battery_full_off_mains_is_refused_and_nothing_is_asked() {
        let (r, asks) = ask(&power(false, false), Some(true), &Request::BatteryAsk(true));
        assert_eq!((r, asks), (Reply::Error("not on mains".into()), 0));
    }

    #[test]
    fn full_without_the_key_or_during_the_one_shot_is_refused() {
        let (r, asks) = ask(&power(true, false), None, &Request::BatteryAsk(true));
        assert_eq!((r, asks), (Reply::Error("the charge limit is not asked here: charge_limit is not true in [battery]".into()), 0));
        let (r, asks) = ask(&power(true, true), Some(true), &Request::BatteryAsk(true));
        assert_eq!((r, asks), (Reply::Error("already charging to 100 %".into()), 0));
    }

    #[test]
    fn keep_outside_the_one_shot_is_refused() {
        let (r, asks) = ask(&power(true, false), Some(true), &Request::BatteryAsk(false));
        assert_eq!((r, asks), (Reply::Error("the limit is already kept".into()), 0));
        let (r, asks) = ask(&power(true, true), Some(true), &Request::BatteryAsk(false));
        assert_eq!((r, asks), (Reply::Done, 1));
    }
}
