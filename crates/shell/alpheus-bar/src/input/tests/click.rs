use super::super::actions::click::*;
use super::super::button::Button;
use super::actions::{act, bar, full, without_quick};
use crate::layout::target::Target;
use alpheus_config::bar::module_id::ModuleId;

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

/// The module a click lands on, for the bubble of a command that could not start: a workspace's is
/// the workspaces module's, a module's (passive or not) its own, the tray's the tray.
#[test]
fn a_target_names_its_module() {
    let ws = Target::Workspace { reference: "1".into(), output: "eDP-1".into() };
    assert_eq!(target_module(&ws), ModuleId::Workspaces);
    assert_eq!(target_module(&Target::Module(ModuleId::Resources)), ModuleId::Resources);
    assert_eq!(target_module(&Target::Passive(ModuleId::Window)), ModuleId::Window);
}
