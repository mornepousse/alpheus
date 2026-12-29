//! The Power tab's items: the charge limit button when the daemon offers it, then one button per
//! session action.
//!
//! The tab's one read is the daemon's last battery reading (`Domain::Battery`, `data.battery`), taken
//! when the tab is shown and after the button, never on a period (`refresh: None`). What a button does is shared code in `commands.rs`: `App::run_command`
//! asks for a confirmation first when the action needs one (`PowerAction::needs_confirm`:
//! reboot and power off), and `App::close_confirm` queues `Op::Power` only when the answer is
//! Confirm (`close_confirm(false)` sends nothing). The commands themselves are in the backend
//! (`SessionPower`), which runs bar.toml's `[quick]` commands; an action whose command is empty is
//! not an item here and not a palette entry.
//!
//! Never:
//! - run a tool: the worker runs the command of `Op::Power`;
//! - draw anything: `ui/row.rs` draws the buttons, in this order.
//!
//! See: docs/features/control-center.md.

use crate::state::intent::command::Command;
use crate::state::item::Item;
use crate::state::loadable::Loadable;
use alpheus_common::backends::power::action::PowerAction;
use alpheus_common::backends::power::session_commands::SessionCommands;
use alpheus_common::wire::battery::BatteryBody;

/// The charge limit button, when the daemon says it can be pressed now: `Keep the limit` during the
/// one-shot, `Charge to 100 % until unplugged` otherwise. The daemon decides (`can_one_shot` is the
/// quick panel's own rule); a missing, loading or failed reading offers nothing.
pub(in crate::app) fn battery_command(battery: &Loadable<BatteryBody>) -> Option<Command> {
    match battery {
        Loadable::Ready(BatteryBody::On(b)) if b.can_one_shot => Some(Command::BatteryAsk(!b.one_shot)),
        _ => None,
    }
}

/// The focusable items of the Power tab: the charge limit button first when shown, then one button
/// per action of `PowerAction::ALL` that `session` offers (bar.toml's `[quick]`: an empty command
/// hides its action), in that order (Lock, Log out, Reboot, Power off).
pub(in crate::app) fn items(session: &SessionCommands, battery: &Loadable<BatteryBody>) -> Vec<Item> {
    let limit = battery_command(battery).map(Item::Button);
    // `[power] builtins = false` hides the menu's four fixed rows.
    let builtin = |a: &&PowerAction| session.shows(**a) && session.power.builtins;
    let fixed = PowerAction::ALL.iter().filter(builtin).map(|a| Item::Button(Command::Power(*a)));
    let own = session.power.entry.iter().enumerate().map(|(i, e)| Item::Button(Command::PowerEntry(i, e.name.clone())));
    limit.into_iter().chain(fixed).chain(own).collect()
}
