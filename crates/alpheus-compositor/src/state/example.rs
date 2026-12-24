//! The reference state the tests of the crates above read.

use super::compositor_state::CompositorState;
use super::toplevel::Toplevel;
use super::window::Window;
use super::workspace::Workspace;

/// Reference state for tests: three screens, an urgent workspace with six
/// windows, a named workspace.
#[cfg(any(test, feature = "testing"))]
pub fn example() -> CompositorState {
    let w = |name: &str, reference: &str, output: &str, windows: u16, urgent: bool, visible: bool, focused: bool| Workspace {
        name: name.into(),
        reference: reference.into(),
        output: output.into(),
        windows,
        urgent,
        visible,
        focused,
    };
    let t = |selector: &str, class: &str, title: &str, workspace: &str, focused: bool| Toplevel {
        selector: selector.into(),
        class: class.into(),
        title: title.into(),
        workspace: workspace.into(),
        focused,
        pid: None,
    };
    CompositorState {
        workspaces: vec![
            w("1", "1", "eDP-1", 0, false, true, false),
            w("2", "2", "HDMI-A-1", 1, false, true, true),
            w("4", "4", "HDMI-A-1", 6, true, false, false),
            w("5", "5", "HDMI-A-1", 0, false, false, false),
            w("3", "3", "DVI-I-1", 2, false, true, false),
            w("web", "name:web", "DVI-I-1", 1, false, false, false),
        ],
        window: Some(Window { class: "firefox".into(), title: "Web page — Mozilla Firefox".into() }),
        toplevels: vec![
            t("address:0x5a00000000a1", "Alacritty", "~/projects — zsh", "3", false),
            t("address:0x5a00000000a2", "org.gnome.Nautilus", "Documents", "4", false),
            t("address:0x5a00000000a3", "firefox", "Web page — Mozilla Firefox", "2", true),
        ],
        ..Default::default()
    }
}
