use super::super::session::*;
use crate::layout::icons::POWER;
use alpheus_common::exec::argv::Argv;
use alpheus_config::panels::quick_config::QuickConfig;

/// The four commands set or not by the bits of `mask` (1 lock, 2 logout, 4 reboot, 8 poweroff).
fn config(mask: u8) -> QuickConfig {
    let set = |bit: u8, argv: &[&'static str]| (mask & bit != 0).then(|| Argv::fixed(argv));
    QuickConfig {
        lock: set(1, &["fake-lock"]),
        logout: set(2, &["fake-logout"]),
        reboot: set(4, &["fake-reboot"]),
        poweroff: set(8, &["fake-poweroff"]),
        ..QuickConfig::default()
    }
}

#[test]
fn the_entries_are_the_commands_set_in_their_order() {
    assert_eq!(configured(&QuickConfig::default()), [Session::Lock, Session::Reboot, Session::Poweroff], "logout empty by default");
    for mask in 0..16u8 {
        let want: Vec<Session> = Session::ALL.into_iter().enumerate().filter(|(i, _)| mask & (1 << i) != 0).map(|(_, s)| s).collect();
        assert_eq!(configured(&config(mask)), want, "mask {mask:04b}");
    }
    for mask in 0..16u8 {
        assert_eq!(any_configured(&config(mask)), mask != 0, "mask {mask:04b}");
        assert_eq!(any_configured(&config(mask)), !configured(&config(mask)).is_empty(), "same answer as the list");
    }
    assert_eq!(Session::Poweroff.question(), format!("{POWER} Power off? ⏎"));
    assert_eq!(Session::Reboot.question(), format!("{REBOOT} Reboot? ⏎"));
    assert_eq!(Session::ALL.map(Session::word), ["lock", "log out", "reboot", "power off"]);
    assert_eq!(Session::ALL.map(Session::setting), ["lock", "logout", "reboot", "poweroff"]);
}
