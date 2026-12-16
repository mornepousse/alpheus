//! The Power tab's items: the charge limit button when the daemon offers it, then one button per
//! session action.
//!
//! The tab's one read is the daemon's last battery reading (`Domain::Battery`, `data.battery`), taken
//! when the tab is shown and after the button, never on a period (`refresh: None`). What a button does is shared code in `mod.rs`: `App::run_command`
//! asks for a confirmation first when the action needs one (`PowerAction::needs_confirm`: log out,
//! reboot and power off), and `App::close_confirm` queues `Op::Power` only when the answer is
//! Confirm (`close_confirm(false)` sends nothing). The commands themselves are in the backend
//! (`SessionPower`), which runs bar.toml's `[quick]` commands; an action whose command is empty is
//! not an item here and not a palette entry.
//!
//! Never:
//! - run a tool: the worker runs the command of `Op::Power`;
//! - draw anything: `ui/tabs.rs` draws the buttons, in this order.
//!
//! See: docs/features/control-center.md.

use super::action::Command;
use super::{Item, Loadable};
use crate::backends::{PowerAction, SessionCommands};
use alpheus_common::wire::battery::BatteryBody;

/// The charge limit button, when the daemon says it can be pressed now: `Keep the limit` during the
/// one-shot, `Charge to 100 % until unplugged` otherwise. The daemon decides (`can_one_shot` is the
/// quick panel's own rule); a missing, loading or failed reading offers nothing.
pub(super) fn battery_command(battery: &Loadable<BatteryBody>) -> Option<Command> {
    match battery {
        Loadable::Ready(BatteryBody::On(b)) if b.can_one_shot => Some(Command::BatteryAsk(!b.one_shot)),
        _ => None,
    }
}

/// The focusable items of the Power tab: the charge limit button first when shown, then one button
/// per action of `PowerAction::ALL` that `session` offers (bar.toml's `[quick]`: an empty command
/// hides its action), in that order (Lock, Log out, Suspend, Reboot, Power off).
pub(super) fn items(session: &SessionCommands, battery: &Loadable<BatteryBody>) -> Vec<Item> {
    let limit = battery_command(battery).map(Item::Button);
    // `[power] builtins = false` hides the menu's four fixed rows; Suspend is the tab's own and stays.
    let builtin = |a: &&PowerAction| session.shows(**a) && (session.power.builtins || **a == PowerAction::Suspend);
    let fixed = PowerAction::ALL.iter().filter(builtin).map(|a| Item::Button(Command::Power(*a)));
    let own = session.power.entry.iter().enumerate().map(|(i, e)| Item::Button(Command::PowerEntry(i, e.name.clone())));
    limit.into_iter().chain(fixed).chain(own).collect()
}

#[cfg(test)]
mod tests;
