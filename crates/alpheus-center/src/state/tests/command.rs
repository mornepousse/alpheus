//! Tests of the palette's entries (`state/command.rs`).

use crate::state::intent::command::Command;
use crate::state::intent::command::palette_entries;
use alpheus_common::backends::power::action::PowerAction;
use alpheus_common::backends::power::session_commands::SessionCommands;

#[test]
fn the_palette_lists_every_action() {
    let p =
        palette_entries(&["performance".into(), "balanced".into(), "power-saver".into()], &["Bureau".into()], &SessionCommands::default());
    let labels: Vec<&str> = p.iter().map(|(l, _)| l.as_str()).collect();
    for expected in [
        "Do not disturb",
        "Wi-Fi",
        "Bluetooth",
        "Lock",
        "Power off",
        "Per-app mixer",
        "Choose a network",
        "Pair a device",
        "Go to: Sound",
        "Profile: Balanced",
        "Go to: Displays",
        "Go to: Appearance",
        "Go to: Bluetooth",
        "Display profile: Bureau",
    ] {
        assert!(labels.contains(&expected), "{expected} missing");
    }
    assert!(p.contains(&("Power off".to_string(), Command::Power(PowerAction::Poweroff))));
    assert!(p.contains(&("Display profile: Bureau".to_string(), Command::ApplyDisplayProfile("Bureau".into()))));
}

#[test]
fn the_palette_drops_keep_awake_when_unconfigured() {
    let labels = |s: &SessionCommands| -> Vec<String> { palette_entries(&[], &[], s).into_iter().map(|(l, _)| l).collect() };
    assert!(!labels(&SessionCommands::default()).contains(&"Keep awake".to_string()));
    let configured = SessionCommands { keep_awake: Some(crate::app::center::tabs::home::test_keep_awake()), ..SessionCommands::default() };
    let p = palette_entries(&[], &[], &configured);
    assert!(p.contains(&("Keep awake".to_string(), Command::ToggleKeepAwake)));
}
