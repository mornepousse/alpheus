//! The Power tab's whole screen at 80 by 24, as a snapshot.

use crate::app::center::testing::ready_app;
use crate::state::tab::Tab;
use crate::ui::testing::draw;
use std::time::Instant;

#[test]
fn the_power_tab_at_80_by_24_matches_its_snapshot() {
    let mut a = ready_app();
    a.go_tab(Tab::Power, Instant::now());
    insta::assert_snapshot!("power_tab", draw(&a, 80, 24).0.join("\n"));
}

use crate::state::loadable::Loadable;
use alpheus_common::wire::battery::BatteryBody;
use alpheus_common::wire::battery::info::BatteryInfo;

fn limited(one_shot: bool) -> Loadable<BatteryBody> {
    Loadable::Ready(BatteryBody::On(BatteryInfo {
        limit: Some((75, 80)),
        one_shot,
        can_one_shot: true,
        health: Some(87),
        cycles: Some(277),
        on_mains: Some(true),
    }))
}

fn power_with(battery: Loadable<BatteryBody>, w: u16, h: u16) -> String {
    let mut a = ready_app();
    a.go_tab(Tab::Power, Instant::now());
    a.data.battery = battery;
    draw(&a, w, h).0.join("\n")
}

#[test]
fn the_battery_section_at_80_by_24_matches_its_snapshot() {
    insta::assert_snapshot!("power_tab_battery_80x24", power_with(limited(false), 80, 24));
}

#[test]
fn the_battery_section_in_the_rail_at_87_by_26_matches_its_snapshot() {
    insta::assert_snapshot!("power_tab_battery_87x26", power_with(limited(false), 87, 26));
    insta::assert_snapshot!("power_tab_off_87x26", power_with(Loadable::Ready(BatteryBody::Off), 87, 26));
}

#[test]
fn the_section_says_what_it_shows_and_hides_with_the_battery() {
    let on = power_with(limited(false), 87, 26);
    // The rail's headings are upper case.
    assert!(on.to_lowercase().contains("battery"));
    for want in ["Health 87 % (277 cycles)", "Limit 75 – 80 %", "Charge to 100 % until unplugged", "Lock"] {
        assert!(on.contains(want), "{want}: {on}");
    }
    assert!(power_with(limited(true), 87, 26).contains("Keep the limit"));
    let off = power_with(Loadable::Ready(BatteryBody::Off), 87, 26);
    assert!(!off.to_lowercase().contains("battery") && !off.contains("Health") && off.contains("Lock"), "{off}");
    let down = power_with(Loadable::Failed("the alpheus daemon is not running".into()), 87, 26);
    assert!(down.contains("✗ the alpheus daemon is not running") && down.contains("Lock"), "{down}");
    assert!(!down.contains("Health"));
}

fn with_rows() -> crate::app::center::App {
    use alpheus_common::config::power_menu::entry::PowerEntryConfig;
    let row = |name: &str, confirm| PowerEntryConfig {
        name: name.into(),
        icon: None,
        run: alpheus_common::exec::argv::Argv::fixed(&["example-run"]),
        confirm,
        countdown: None,
    };
    let mut a = ready_app();
    a.session.power.entry = vec![row("Example Backup", false), row("Example Wipe", true)];
    a.go_tab(Tab::Power, Instant::now());
    a
}

#[test]
fn the_menus_own_rows_at_80_by_24_match_their_snapshot() {
    insta::assert_snapshot!("power_tab_own_rows", draw(&with_rows(), 80, 24).0.join("\n"));
}

#[test]
fn a_confirming_row_is_asked_by_its_name() {
    let mut a = with_rows();
    a.run_command(crate::state::intent::command::Command::PowerEntry(1, "Example Wipe".into()), Instant::now());
    let text = draw(&a, 80, 24).0.join("\n");
    assert!(text.contains("Confirmation") && text.contains("Example Wipe?"), "{text}");
}
