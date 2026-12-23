//! A button the user bound (`[bindings.<module>]`), read before any default, and the clicks the
//! daemon handles itself, which are no command at all.

use super::{Action, SINK, open_tab, substitute, tab, wpctl};
use crate::input::button::Button;
use crate::layout::grid::Target;
use crate::state::bar::Bar;
use crate::state::modules::ModuleRow as _;
use alpheus_common::launcher_ipc::CenterAsk;
use alpheus_config::config::{Binding, ModuleId, Verb};
use alpheus_vocab::vocab::Control;
use alpheus_vocab::vocab::ModulePopup;

/// What a bound button does (`[bindings.<module>]`), read before any default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bound {
    /// `none`: the button's default silenced.
    Nothing,
    /// An argv run as written: the user's, `open_tab`'s or `mute`'s.
    Run(Vec<String>),
    /// The managed window on the module's tab: `open_tab` with `[actions] open_tab` empty.
    Center(CenterAsk),
    /// A module popup toggled under the zone pressed: `popup`, `quick`.
    Popup(ModulePopup),
    /// The launcher toggled, as its button does (`decide_click`).
    Launcher,
    /// Do not disturb flipped, as the bell's middle button does.
    Dnd,
}

/// The binding of `b` on `target` in the bar of `output`, or None when that button is not bound
/// (today's behaviour then). Only module zones take bindings, `Passive` ones included; a command's
/// `{tab}` (the module's control-center tab) and `{output}` (the bar's connector) are replaced in
/// one pass, each argument staying one argument.
pub fn bound(bar: &Bar, output: &str, target: &Target, b: Button) -> Option<Bound> {
    let (Target::Module(m) | Target::Passive(m)) = target else { return None };
    let buttons = bar.config.bindings.get(m)?;
    let binding = match b {
        Button::Left => &buttons.left,
        Button::Middle => &buttons.middle,
        Button::Right => &buttons.right,
        Button::WheelUp => &buttons.wheel_up,
        Button::WheelDown => &buttons.wheel_down,
    };
    Some(match binding.as_ref()? {
        Binding::Command(argv) => {
            let tab = tab(*m).unwrap_or("{tab}");
            Bound::Run(argv.iter().map(|a| substitute(a, &[("{tab}", tab), ("{output}", output)])).collect())
        }
        // `check_bindings` refused the verbs whose popup or tab is missing; were one to slip
        // through, the button does nothing rather than today's default.
        Binding::Verb(Verb::None) => Bound::Nothing,
        Binding::Verb(Verb::Mute) => Bound::Run(wpctl(&["set-mute", SINK, "toggle"])),
        Binding::Verb(Verb::OpenTab) => match open_tab(bar, *m) {
            Some(Action::Run(argv)) => Bound::Run(argv),
            Some(Action::Center(ask)) => Bound::Center(ask),
            None => Bound::Nothing,
        },
        Binding::Verb(Verb::Popup) => m.spec().popup.map_or(Bound::Nothing, Bound::Popup),
        Binding::Verb(Verb::Quick) => Bound::Popup(ModulePopup::Quick),
        Binding::Verb(Verb::Launcher) => Bound::Launcher,
        Binding::Verb(Verb::Dnd) => Bound::Dnd,
    })
}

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
