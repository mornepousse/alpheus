//! Tests of the failed-units glue: where the user manager's count starts, and the defaults the
//! system bus reader shares with the configuration.

use crate::features::failed::*;

use alpheus_config::{bar::bar_config::BarConfig, modules::failed_config::FailedConfig};

#[test]
fn the_user_managers_count_starts_only_on_a_bus_that_exists() {
    use alpheus_session_bus::conn::hosting::Host;
    assert!(!start_plan(Host::Nothing), "no module asks for it");
    assert!(!start_plan(Host::NoBus), "no session bus");
    assert!(start_plan(Host::OnBus) && start_plan(Host::OwnBus));
}

#[test]
fn failed_defaults_and_settings() {
    let d = FailedConfig::default();
    assert_eq!((d.user_units, d.subscribe, d.notify), (true, true, false), "subscribe is on by default (an instant icon); no notice");
    assert_eq!(BarConfig::default().failed, d);
    assert_eq!(
        alpheus_sources_dbus::machine::units_options::UnitsOptions::default().subscribe,
        d.subscribe,
        "the source's own default follows the config's"
    );
    assert_eq!(BarConfig::from_text("height = 22").unwrap().failed, d, "absent: defaults");
    let c = BarConfig::from_text("[failed]\nsubscribe = false\nnotify = true\n").unwrap();
    assert_eq!((c.failed.user_units, c.failed.subscribe, c.failed.notify), (true, false, true), "subscribe = false is still honoured");
    assert!(BarConfig::from_text("[failed]\nunits = 3\n").is_err(), "unknown keys are still rejected");
}
