use super::super::actions::run::*;
use super::super::button::Button;
use super::actions::{act, bar, full, without_quick};
use alpheus_common::exec::ExecError;
use alpheus_common::exec::fake::FakeExecutor;

#[test]
fn click_chain_coordinate_cell_zone_command() {
    let b = bar();
    let g = b.grid("HDMI-A-1", 100); // launcher button in cell 1, "4" in cells 11 to 19 (x = 100 is cell 12)
    // 8 px advance at scale 1, 16 px at scale 2: same cell.
    assert_eq!(click(&b, "HDMI-A-1", &g, 100.0, 1, 8.0, Button::Left), act(&["alpheus-wm", "workspace", "4", "HDMI-A-1"]));
    assert_eq!(click(&b, "HDMI-A-1", &g, 100.0, 2, 16.0, Button::Left), act(&["alpheus-wm", "workspace", "4", "HDMI-A-1"]));
    assert_eq!(click(&b, "HDMI-A-1", &g, 4.0, 1, 8.0, Button::Left), None, "margin");
    assert_eq!(click(&b, "HDMI-A-1", &g, 12.0, 1, 8.0, Button::Left), None, "launcher button: no command");
    assert_eq!(click(&b, "HDMI-A-1", &g, 400.0, 1, 8.0, Button::Left), None, "title");
    assert_eq!(click(&b, "HDMI-A-1", &g, 100.0, 1, 8.0, Button::WheelDown), act(&["alpheus-wm", "workspace", "4", "HDMI-A-1"]));
}

#[test]
fn run_through_the_injected_executor() {
    let fake = FakeExecutor::new();
    let _ = run(&fake, &["alpheus-wm".into(), "workspace".into(), "4".into(), "HDMI-A-1".into()]);
    assert_eq!(run(&fake, &[]), Ok(()));
    assert_eq!(fake.calls(), ["alpheus-wm workspace 4 HDMI-A-1"]);
}

#[test]
fn middle_click_on_the_drawn_volume_mutes() {
    let b = without_quick(full());
    let g = b.grid("HDMI-A-1", 160);
    let col = g.cells().iter().position(|c| c.ch == crate::layout::segments::glyphs::VOLUME_HIGH).unwrap();
    let x = col as f64 * 8.0 + 4.0;
    assert_eq!(click(&b, "HDMI-A-1", &g, x, 1, 8.0, Button::Middle), act(&["wpctl", "set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"]));
    assert_eq!(
        click(&b, "HDMI-A-1", &g, x, 1, 8.0, Button::WheelUp),
        act(&["wpctl", "set-volume", "-l", "1.0", "@DEFAULT_AUDIO_SINK@", "5%+"])
    );
}

/// A failed start logs a fixed line: never the command, whose program or arguments may name the
/// user, nor the error's own text.
#[test]
fn a_failed_start_logs_a_kind_word_and_no_command() {
    let argv = vec!["/home/someone/bin/open".to_string(), "--file".into(), "/home/someone/notes".into()];
    let fake = FakeExecutor::new();
    let mut lines = Vec::new();
    assert_eq!(run_logged(&fake, &argv, &mut |l| lines.push(l.to_string())), Err("not found"), "the kind, for the bubble");
    assert_eq!(lines, ["action: could not start (not found)"]);
    let fake = FakeExecutor::new();
    fake.respond("/home/someone/bin/open --file /home/someone/notes", Err(ExecError::Io("/home/someone/notes: busy".into())));
    let mut lines = Vec::new();
    let _ = run_logged(&fake, &argv, &mut |l| lines.push(l.to_string()));
    assert_eq!(lines, ["action: could not start (io)"]);
    let ok = FakeExecutor::new();
    ok.ok("/home/someone/bin/open --file /home/someone/notes", "");
    let mut lines = Vec::new();
    assert_eq!(run_logged(&ok, &argv, &mut |l| lines.push(l.to_string())), Ok(()));
    assert!(lines.is_empty(), "a start that works logs nothing: {lines:?}");
    assert_eq!(run_logged(&fake, &[], &mut |l| lines.push(l.to_string())), Ok(()));
    assert!(lines.is_empty(), "an empty command is nothing to run");
}
