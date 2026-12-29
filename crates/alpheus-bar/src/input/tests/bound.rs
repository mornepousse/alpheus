use super::super::actions::SINK;
use super::super::actions::bound::*;
use super::super::button::Button;
use super::actions::{full, workspace};
use crate::layout::target::Target;
use crate::state::bar::Bar;
use alpheus_common::exec::argv::Argv;
use alpheus_common::launcher_ipc::verbs::center::CenterAsk;
use alpheus_config::bar::{bar_config::BarConfig, module_id::ModuleId};
use alpheus_vocab::popup::module_popup::ModulePopup;

/// `full()` with `bindings` (bar.toml text) read the way the file is.
fn bound_bar(bindings: &str) -> Bar {
    let mut b = full();
    b.config = BarConfig::from_text(bindings).unwrap();
    b
}

#[expect(clippy::unnecessary_wraps, reason = "a fixture for the `Option` field the tests compare")]
fn run_argv(v: &[&str]) -> Option<Bound> {
    Some(Bound::Run(Argv::new(v.iter().map(|s| s.to_string()).collect()).unwrap()))
}

#[test]
fn a_command_binding_runs_as_written() {
    let b = bound_bar("[bindings.volume]\nright = [\"my-mixer\", \"{output}\", \"{tab}\"]");
    assert_eq!(bound(&b, "DP-1", &Target::Module(ModuleId::Volume), Button::Right), run_argv(&["my-mixer", "DP-1", "sound"]));
    let b = bound_bar("[bindings.window]\nmiddle = [\"x; $(y)\", \"{output}\"]");
    assert_eq!(
        bound(&b, "DP-1", &Target::Passive(ModuleId::Window), Button::Middle),
        run_argv(&["x; $(y)", "DP-1"]),
        "a passive zone runs its binding; the argument stays one, never a shell"
    );
}

#[test]
fn each_verb_resolves() {
    let b = bound_bar(
        "[bindings.volume]\nleft = \"none\"\nright = \"mute\"\nmiddle = \"open_tab\"\nwheel_up = \"quick\"\nwheel_down = \"launcher\"\n\
         [bindings.clock]\nleft = \"popup\"\nmiddle = \"dnd\"",
    );
    let v = Target::Module(ModuleId::Volume);
    assert_eq!(bound(&b, "DP-1", &v, Button::Left), Some(Bound::Nothing));
    assert_eq!(bound(&b, "DP-1", &v, Button::Right), run_argv(&["wpctl", "set-mute", SINK, "toggle"]));
    assert_eq!(bound(&b, "DP-1", &v, Button::Middle), Some(Bound::Center(CenterAsk { tab: Some("sound".into()), then: None })));
    assert_eq!(bound(&b, "DP-1", &v, Button::WheelUp), Some(Bound::Popup(ModulePopup::Quick)));
    assert_eq!(bound(&b, "DP-1", &v, Button::WheelDown), Some(Bound::Launcher));
    let c = Target::Module(ModuleId::Clock);
    assert_eq!(bound(&b, "DP-1", &c, Button::Left), Some(Bound::Popup(ModulePopup::Calendar)));
    assert_eq!(bound(&b, "DP-1", &c, Button::Middle), Some(Bound::Dnd));
    assert_eq!(bound(&b, "DP-1", &Target::Passive(ModuleId::Clock), Button::Left), Some(Bound::Popup(ModulePopup::Calendar)));
}

#[test]
fn an_unbound_button_keeps_today() {
    let b = bound_bar("[bindings.volume]\nright = [\"my-mixer\"]");
    let v = Target::Module(ModuleId::Volume);
    for bt in [Button::Left, Button::Middle, Button::WheelUp, Button::WheelDown] {
        assert_eq!(bound(&b, "DP-1", &v, bt), None, "{bt:?}");
    }
    assert_eq!(bound(&b, "DP-1", &Target::Module(ModuleId::Clock), Button::Right), None, "another module");
    assert_eq!(bound(&b, "DP-1", &workspace("1", "DP-1"), Button::Right), None, "a workspace takes no binding");
}

#[test]
fn bindings_still_win_over_the_rule() {
    let mut b = bound_bar("[bindings.volume]\nright = [\"my-mixer\", \"{output}\"]");
    b.config.modules.retain(|m| *m != ModuleId::Quick);
    assert_eq!(bound(&b, "DP-1", &Target::Module(ModuleId::Volume), Button::Right), run_argv(&["my-mixer", "DP-1"]));
}
