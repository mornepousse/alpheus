use super::super::actions::command;
use super::super::actions::direct::*;
use super::super::button::Button;
use super::actions::{bar, full, workspace};
use crate::layout::target::Target;
use alpheus_config::bar::module_id::ModuleId;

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
    use alpheus_vocab::media::control::Control;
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
