//! `Bound`, what a button the user bound does (`[bindings.<module>]`). It is read before any
//! default.

use super::{ClickAction, SINK, filled, open_tab, tab, wpctl};
use crate::input::button::Button;
use crate::layout::target::Target;
use crate::state::bar::Bar;
use crate::state::modules::row::ModuleRow as _;
use alpheus_common::exec::argv::Argv;
use alpheus_config::commands::{binding::Binding, verb::Verb};
use alpheus_ipc::launcher_ipc::verbs::center::CenterAsk;
use alpheus_vocab::popup::module_popup::ModulePopup;

/// What a bound button does (`[bindings.<module>]`), read before any default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bound {
    /// `none`: the button's default silenced.
    Nothing,
    /// An argv run as written: the user's, `open_tab`'s or `mute`'s.
    Run(Argv),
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
    if let Target::CustomSlot(id) = target {
        let slot = bar.config.custom.iter().find(|c| c.id == *id)?;
        let argv = match b {
            Button::Left => slot.left.as_ref()?,
            Button::Middle => slot.middle.as_ref()?,
            Button::Right => slot.right.as_ref()?,
            Button::WheelUp => slot.wheel_up.as_ref()?,
            Button::WheelDown => slot.wheel_down.as_ref()?,
        };
        return Some(filled(argv, &[("{output}", output)]).map_or(Bound::Nothing, Bound::Run));
    }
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
            filled(argv, &[("{tab}", tab), ("{output}", output)]).map_or(Bound::Nothing, Bound::Run)
        }
        // `check_bindings` refused the verbs whose popup or tab is missing; were one to slip
        // through, the button does nothing rather than today's default.
        Binding::Verb(Verb::None) => Bound::Nothing,
        Binding::Verb(Verb::Mute) => Bound::Run(wpctl(&["set-mute", SINK, "toggle"])),
        Binding::Verb(Verb::OpenTab) => match open_tab(bar, *m) {
            Some(ClickAction::Run(argv)) => Bound::Run(argv),
            Some(ClickAction::Center(ask)) => Bound::Center(ask),
            None => Bound::Nothing,
        },
        Binding::Verb(Verb::Popup) => m.spec().popup.map_or(Bound::Nothing, Bound::Popup),
        Binding::Verb(Verb::Quick) => Bound::Popup(ModulePopup::Quick),
        Binding::Verb(Verb::Launcher) => Bound::Launcher,
        Binding::Verb(Verb::Dnd) => Bound::Dnd,
    })
}
