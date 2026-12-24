//! What a whole `bar.toml` gives for `battery_config.rs`.

use crate::bar::bar_config::BarConfig;
use crate::modules::battery_visibility::BatteryVisibility;

#[test]
fn battery_defaults_and_settings() {
    let d = BarConfig::default();
    assert_eq!((d.battery.peripherals, d.battery.coarse), (BatteryVisibility::Always, BatteryVisibility::Low));
    let text = "[battery]\nperipherals = \"low\"\ncoarse = \"never\"\n";
    let c = BarConfig::from_text(text).unwrap();
    assert_eq!((c.battery.peripherals, c.battery.coarse), (BatteryVisibility::Low, BatteryVisibility::Never));
    let text = "[battery]\nperipherals = \"never\"\ncoarse = \"always\"\n";
    let c = BarConfig::from_text(text).unwrap();
    assert_eq!((c.battery.peripherals, c.battery.coarse), (BatteryVisibility::Never, BatteryVisibility::Always));
}

#[test]
fn battery_charge_limit_is_optional_and_needs_the_battery_module() {
    let text = |t: &str| BarConfig::from_text(t);
    assert_eq!(BarConfig::default().battery.charge_limit, None);
    assert_eq!(text("[battery]\ncoarse = \"low\"\n").unwrap().battery.charge_limit, None);
    assert_eq!(text("[battery]\ncharge_limit = true\n").unwrap().battery.charge_limit, Some(true));
    assert_eq!(text("[battery]\ncharge_limit = false\n").unwrap().battery.charge_limit, Some(false));
    for v in ["true", "false"] {
        let e = text(&format!("modules = [\"clock\"]\n[battery]\ncharge_limit = {v}\n")).unwrap_err();
        assert!(e.contains("battery.charge_limit needs \"battery\" in modules"), "{e}");
    }
    // The panel is not needed: the start and unplug rules are the daemon's.
    assert!(text("modules = [\"battery\", \"clock\"]\n[battery]\ncharge_limit = true\n").is_ok());
    // Without the key, any modules do.
    assert!(text("modules = [\"clock\"]\n").is_ok());
}

#[test]
fn battery_refused_with_reason() {
    let err = |t: &str| BarConfig::from_text(t).unwrap_err();
    assert!(err("[battery]\nperipherals = \"sometimes\"").contains("sometimes"));
    assert!(err("[battery]\ncoarse = \"soon\"").contains("soon"));
    assert!(err("[battery]\nshown = true").contains("shown"), "unknown key refused");
}

#[test]
fn battery_warn_defaults_dedups_and_sorts() {
    assert_eq!(BarConfig::default().battery.warn, [20, 10, 5]);
    assert_eq!(BarConfig::from_text("").unwrap().battery.warn, [20, 10, 5]);
    assert!(BarConfig::from_text("[battery]\nwarn = []").unwrap().battery.warn.is_empty());
    assert_eq!(BarConfig::from_text("[battery]\nwarn = [5, 20, 10, 20]").unwrap().battery.warn, [20, 10, 5]);
    for bad in [0, 100] {
        assert_eq!(
            BarConfig::from_text(&format!("[battery]\nwarn = [{bad}]")).unwrap_err(),
            format!("battery.warn: {bad} out of range 1 to 99")
        );
    }
}
