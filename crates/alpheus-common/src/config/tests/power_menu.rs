//! Tests of the `[power]` check.

use crate::config::power_menu::entry::PowerEntryConfig;
use crate::config::power_menu::*;

fn row(name: &str, run: &[&str]) -> PowerEntryConfig {
    PowerEntryConfig { name: name.into(), icon: None, run: run.iter().map(|s| s.to_string()).collect(), confirm: false, countdown: None }
}

fn with(entry: Vec<PowerEntryConfig>) -> PowerConfig {
    PowerConfig { entry, ..PowerConfig::default() }
}

#[test]
fn the_defaults_change_nothing() {
    let p = PowerConfig::default();
    assert_eq!((p.countdown, p.builtins, p.entry.len()), (0, true, 0));
    assert_eq!(check_power(&p), Ok(()));
}

#[test]
fn a_good_row_passes_and_a_bad_one_is_named_by_its_position() {
    assert_eq!(check_power(&with(vec![row("Lock", &["fake-lock"])])), Ok(()));
    for (bad, key) in [
        (row("", &["x"]), "power.entry 2: name"),
        (row("a\nb", &["x"]), "power.entry 2: name holds"),
        (row("a", &[]), "power.entry 2: run empty"),
        (row("a", &[" "]), "power.entry 2: the program is blank"),
        (row("a", &["x", "a\0b"]), "power.entry 2: an argument holds a NUL"),
        (row("a", &["systemctl", "Hybrid-Sleep"]), "power.entry 2: an argument of run contains"),
    ] {
        let err = check_power(&with(vec![row("ok", &["x"]), bad])).unwrap_err();
        assert!(err.starts_with(key), "{err}");
    }
}

#[test]
fn the_bounds_are_checked() {
    let mut p = PowerConfig { countdown: POWER_COUNTDOWN_MAX + 1, ..PowerConfig::default() };
    assert!(check_power(&p).unwrap_err().starts_with("power.countdown"));
    p.countdown = POWER_COUNTDOWN_MAX;
    assert_eq!(check_power(&p), Ok(()));
    let rows = (0..=POWER_ENTRIES_MAX).map(|i| row(&format!("r{i}"), &["x"])).collect();
    assert!(check_power(&with(rows)).unwrap_err().starts_with("power.entry: at most"));
    assert!(check_power(&with(vec![row(&"n".repeat(POWER_NAME_MAX + 1), &["x"])])).is_err());
}

#[test]
fn the_error_never_carries_the_row() {
    let err = check_power(&with(vec![row("Secret-Name", &["secret-program", "wlopm"])])).unwrap_err();
    assert!(!err.contains("Secret-Name") && !err.contains("secret-program"), "{err}");
}
