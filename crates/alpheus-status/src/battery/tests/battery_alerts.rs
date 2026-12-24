//! Tests of the battery alerts: each threshold once, the re-arming, the held-back alert and the
//! notification's texts. No clock and no server: each test feeds the readings it wants.

use crate::battery::alert::Alert;
use crate::battery::battery_alerts::BatteryAlerts;
use crate::battery::battery_alerts::alert_notification;
use crate::battery::battery_alerts::alerts_wanted;
use crate::battery::tests::support::alert;
use crate::battery::tests::support::at;
use crate::battery::tests::support::c;
use crate::battery::tests::support::d;
use alpheus_config::bar::module_id::ModuleId;
use alpheus_vocab::notify::incoming::BATTERY_TAG;
use alpheus_vocab::notify::urgency::Urgency;
use alpheus_vocab::power::charge::Charge;

#[test]
fn crossing_each_threshold_alerts_once() {
    let mut a = BatteryAlerts::new(&[20, 10, 5]);
    assert_eq!(a.feed(d(25), true), None);
    assert_eq!(a.feed(d(20), true), alert(20, 20, false));
    assert_eq!(a.feed(d(19), true), None);
    assert_eq!(a.feed(d(10), true), alert(10, 10, false));
    assert_eq!(a.feed(d(9), true), None);
    assert_eq!(a.feed(d(5), true), alert(5, 5, true));
    assert_eq!(a.feed(d(4), true), None);
}

#[test]
fn a_start_below_alerts_once_for_the_lowest_crossed() {
    let mut a = BatteryAlerts::new(&[20, 10, 5]);
    assert_eq!(a.feed(d(8), true), alert(10, 8, false));
    assert_eq!(a.feed(d(7), true), None);
    assert_eq!(a.feed(d(5), true), alert(5, 5, true));
}

#[test]
fn a_jump_past_two_thresholds_alerts_once() {
    let mut a = BatteryAlerts::new(&[20, 10, 5]);
    assert_eq!(a.feed(d(25), true), None);
    assert_eq!(a.feed(d(9), true), alert(10, 9, false));
    assert_eq!(a.feed(d(9), true), None);
}

#[test]
fn jitter_around_a_threshold_alerts_once() {
    let mut a = BatteryAlerts::new(&[20, 10, 5]);
    assert_eq!(a.feed(d(20), true), alert(20, 20, false));
    assert_eq!(a.feed(d(21), true), None);
    assert_eq!(a.feed(d(20), true), None);
}

#[test]
fn charging_or_full_rearms() {
    for charge in [Charge::Charging, Charge::Full, Charge::PendingCharge] {
        let mut a = BatteryAlerts::new(&[20, 10, 5]);
        assert_eq!(a.feed(d(20), true), alert(20, 20, false));
        assert_eq!(a.feed(at(15, charge), true), None);
        assert_eq!(a.feed(d(15), true), alert(20, 15, false), "{charge:?}");
    }
    let mut a = BatteryAlerts::new(&[20, 10, 5]);
    assert_eq!(a.feed(d(20), true), alert(20, 20, false));
    assert_eq!(a.feed(c(15), true), None);
    assert_eq!(a.feed(d(15), true), alert(20, 15, false), "a plain charge re-arms");
    assert_eq!(a.feed(at(15, Charge::Unknown), true), None);
    assert_eq!(a.feed(d(15), true), None, "unknown re-arms nothing");
}

#[test]
fn an_alert_while_not_serving_waits_for_the_server() {
    let mut a = BatteryAlerts::new(&[20, 10, 5]);
    assert_eq!(a.feed(d(8), false), None);
    assert_eq!(a.last(), d(8));
    assert_eq!(a.feed(a.last(), true), alert(10, 8, false), "served: exactly one, for 10 %");
    assert_eq!(a.feed(d(8), true), None);
    assert_eq!(a.feed(a.last(), true), None);
}

#[test]
fn no_battery_or_no_threshold_never_alerts() {
    let mut a = BatteryAlerts::new(&[20, 10, 5]);
    assert_eq!(a.feed(None, true), None);
    let mut a = BatteryAlerts::new(&[]);
    assert_eq!(a.feed(d(1), true), None);
}

#[test]
fn an_alert_becomes_a_device_warning_notification_with_its_texts() {
    let n = alert_notification(Alert::new(20, 19, false));
    assert_eq!(
        (n.app_name.as_str(), n.summary.as_str(), n.body.as_str(), n.urgency),
        ("alpheus", "Battery low", "19 % left", Urgency::Normal)
    );
    assert_eq!((n.expire_ms, n.category.as_deref(), n.replaces_id), (-1, Some("device.warning"), 0));
    let n = alert_notification(Alert::new(5, 5, true));
    assert_eq!((n.summary.as_str(), n.urgency), ("Battery critical", Urgency::Critical));
}

#[test]
fn battery_alert_has_a_default_action() {
    for critical in [false, true] {
        let n = alert_notification(Alert::new(5, 5, critical));
        assert_eq!(n.actions.iter().map(|a| a.key.as_str()).collect::<Vec<_>>(), ["default"], "critical {critical}");
        assert_eq!(n.tag.as_deref(), Some(BATTERY_TAG), "critical {critical}");
    }
}

#[test]
fn alerts_need_both_modules_and_a_threshold() {
    use ModuleId::{Battery, Clock, Notifications};
    assert!(alerts_wanted(&[Battery, Notifications, Clock], &[20]));
    assert!(!alerts_wanted(&[Battery, Clock], &[20]));
    assert!(!alerts_wanted(&[Notifications, Clock], &[20]));
    assert!(!alerts_wanted(&[Battery, Notifications], &[]));
}
