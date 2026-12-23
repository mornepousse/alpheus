use super::super::actions::bound::*;
use super::super::actions::{SINK, command};
use super::super::button::Button;
use super::actions::{bar, full, workspace};
use crate::layout::grid::Target;
use crate::state::bar::Bar;
use alpheus_common::launcher_ipc::CenterAsk;
use alpheus_config::config::{BarConfig, ModuleId};
use alpheus_vocab::vocab::ModulePopup;

#[test]
fn only_the_timer_chips_middle_button_is_the_timers() {
    let timer = Target::Module(ModuleId::Timer);
    assert!(timer_middle(&timer, Button::Middle));
    for b in [Button::Left, Button::Right, Button::WheelUp, Button::WheelDown] {
        assert!(!timer_middle(&timer, b), "{b:?}");
    }
    assert!(!timer_middle(&Target::Module(ModuleId::Media), Button::Middle));
}

#[test]
fn the_media_module_answers_the_middle_button_and_the_wheel() {
    use alpheus_vocab::vocab::Control;
    let media = Target::Module(ModuleId::Media);
    assert_eq!(media_control(&media, Button::Middle), Some(Control::PlayPause));
    assert_eq!(media_control(&media, Button::WheelUp), Some(Control::Next), "up is next");
    assert_eq!(media_control(&media, Button::WheelDown), Some(Control::Previous));
    assert_eq!(media_control(&media, Button::Left), None, "the popup's, not a control");
    assert_eq!(media_control(&media, Button::Right), None);
    assert_eq!(media_control(&Target::Module(ModuleId::Volume), Button::Middle), None, "another module: its own action");
}

#[test]
fn only_a_middle_click_on_the_bell_toggles_do_not_disturb() {
    let bell = Target::Module(ModuleId::Notifications);
    assert!(toggles_dnd(&bell, Button::Middle));
    for b in [Button::Left, Button::Right, Button::WheelUp, Button::WheelDown] {
        assert!(!toggles_dnd(&bell, b), "{b:?}");
    }
    assert!(!toggles_dnd(&Target::Module(ModuleId::Media), Button::Middle), "the media's middle button is its own");
    let bar = bar();
    for b in [Button::Left, Button::Right, Button::Middle, Button::WheelUp, Button::WheelDown] {
        assert_eq!(command(&bar, "DP-1", &bell, b), None, "{b:?}: the daemon acts itself, never a process");
    }
}

#[test]
fn only_a_left_click_on_the_launcher_button_toggles_the_launcher() {
    let b = full();
    let l = Target::Module(ModuleId::Launcher);
    assert!(toggles_launcher(&l, Button::Left));
    for other in [Button::Right, Button::Middle, Button::WheelUp, Button::WheelDown] {
        assert!(!toggles_launcher(&l, other), "{other:?}");
        assert_eq!(command(&b, "eDP-1", &l, other), None, "{other:?}");
    }
    assert_eq!(command(&b, "eDP-1", &l, Button::Left), None, "the daemon opens it itself: no command");
    for t in [Target::Module(ModuleId::Volume), Target::Module(ModuleId::Clock), workspace("1", "eDP-1")] {
        assert!(!toggles_launcher(&t, Button::Left), "{t:?}");
    }
}

/// The right click on the launcher button opens the Tools menu, inside the daemon: the one mouse
/// way to every action of the shell when nothing is bound.
#[test]
fn a_right_click_on_the_launcher_button_opens_the_tools_menu() {
    let l = Target::Module(ModuleId::Launcher);
    assert!(opens_tools(&l, Button::Right));
    for other in [Button::Left, Button::Middle, Button::WheelUp, Button::WheelDown] {
        assert!(!opens_tools(&l, other), "{other:?}");
    }
    for t in [Target::Module(ModuleId::Quick), Target::Module(ModuleId::Clock), workspace("1", "eDP-1")] {
        assert!(!opens_tools(&t, Button::Right), "{t:?}");
    }
}

/// `full()` with `bindings` (bar.toml text) read the way the file is.
fn bound_bar(bindings: &str) -> Bar {
    let mut b = full();
    b.config = BarConfig::from_text(bindings).unwrap();
    b
}

fn run_argv(v: &[&str]) -> Option<Bound> {
    Some(Bound::Run(v.iter().map(|s| s.to_string()).collect()))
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
