//! The clicks the daemon answers itself, starting no command. Each question here says whether a
//! press on a zone is one of them.

use crate::input::button::Button;
use crate::layout::target::Target;
use alpheus_config::bar::module_id::ModuleId;
use alpheus_vocab::media::control::Control;

/// Left click on the launcher button: the daemon toggles its launcher
/// itself, nothing is run.
pub fn toggles_launcher(target: &Target, b: Button) -> bool {
    b == Button::Left && *target == Target::Module(ModuleId::Launcher)
}

/// Right click on the launcher button: the daemon opens its Tools menu itself, nothing is run.
pub fn opens_tools(target: &Target, b: Button) -> bool {
    b == Button::Right && *target == Target::Module(ModuleId::Launcher)
}

/// The bell's middle button: do-not-disturb flips inside the daemon,
/// nothing is run. The left button is the panel's (`ModulePopup`).
pub fn toggles_dnd(target: &Target, b: Button) -> bool {
    b == Button::Middle && *target == Target::Module(ModuleId::Notifications)
}

/// The timer chip's middle button: handled inside the daemon, nothing is run.
/// The left button is the popup's, right and the wheel do nothing.
pub fn timer_middle(target: &Target, b: Button) -> bool {
    b == Button::Middle && *target == Target::Module(ModuleId::Timer)
}

/// The media module's middle button and wheel: a D-Bus call to the active player
/// (`Mpris::control`), never a command; the left button is its popup's (`ModulePopup`).
pub fn media_control(target: &Target, b: Button) -> Option<Control> {
    match (target, b) {
        (Target::Module(ModuleId::Media), Button::Middle) => Some(Control::PlayPause),
        (Target::Module(ModuleId::Media), Button::WheelUp) => Some(Control::Next),
        (Target::Module(ModuleId::Media), Button::WheelDown) => Some(Control::Previous),
        _ => None,
    }
}
