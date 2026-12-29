//! `Click`, what the left click of a `--popup` word's module does, and the cells it hangs from.

use alpheus_bar::input::actions::bound::Bound;
use alpheus_bar::input::actions::module_popup_of;
use alpheus_bar::input::actions::{self, ClickAction};
use alpheus_bar::input::button::Button;
use alpheus_bar::layout::grid::Grid;
use alpheus_bar::layout::target::Target;
use alpheus_bar::state::bar::Bar;
use alpheus_common::launcher_ipc::verbs::popup::PopupVerb;
use alpheus_config::bar::module_id::ModuleId;
use alpheus_vocab::popup::anchor::Anchor;
use alpheus_vocab::popup::module_popup::ModulePopup;

/// What the left click of a module does.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Click {
    /// The user's `[bindings]` left button.
    Bound(Bound),
    /// The module's popup, toggled under its cells.
    Popup(ModulePopup),
    /// The module's tab or command, or nothing.
    Action(Option<ClickAction>),
}

/// The module a word names.
fn module_of(verb: PopupVerb) -> ModuleId {
    match verb {
        PopupVerb::Media => ModuleId::Media,
        PopupVerb::Privacy => ModuleId::Privacy,
        PopupVerb::Shield => ModuleId::Shield,
        PopupVerb::Volume => ModuleId::Volume,
        PopupVerb::Network => ModuleId::Network,
        PopupVerb::Bluetooth => ModuleId::Bluetooth,
        PopupVerb::Battery => ModuleId::Battery,
        PopupVerb::Resources => ModuleId::Resources,
        PopupVerb::Notifications => ModuleId::Notifications,
        PopupVerb::Timer => ModuleId::Timer,
        PopupVerb::Clock => ModuleId::Clock,
        PopupVerb::Power => ModuleId::Power,
    }
}

/// The left click of `verb`'s module on `grid` (the bar of `output`), with the cells it would
/// anchor to; the refusal when the module is not in `modules` or has no cell on that grid.
pub(super) fn resolve(bar: &Bar, output: &str, grid: Option<&Grid>, verb: PopupVerb) -> Result<(Click, Anchor, Target), String> {
    let id = module_of(verb);
    let refusal = || format!("the {} module is not on the bar", verb.word());
    if !bar.config.modules.contains(&id) {
        return Err(refusal());
    }
    let zone = grid
        .and_then(|g| g.zones().iter().find(|z| matches!(&z.target, Target::Module(m) | Target::Passive(m) if *m == id)))
        .ok_or_else(refusal)?;
    let anchor = Anchor { output: output.to_owned(), start: zone.start, end: zone.end };
    let target = zone.target.clone();
    let quick = bar.config.modules.contains(&ModuleId::Quick);
    let click = match actions::bound::bound(bar, output, &target, Button::Left) {
        Some(b) => Click::Bound(b),
        None => match module_popup_of(&target, Button::Left, quick) {
            Some(p) => Click::Popup(p),
            None => Click::Action(actions::action(bar, output, &target, Button::Left)),
        },
    };
    Ok((click, anchor, target))
}
