//! What a command, a toggle, Enter and the adjust keys do to the app and the worker's queue. What
//! each switch shows and what pressing it sends are here too.

use super::App;
use super::STEP;
use super::tabs::{bluetooth, displays, network};
use crate::backends::notifications::dnd_state::DndState;
use crate::run::worker::op::Op;
use crate::state::intent::command::Command;
use crate::state::intent::external::External;
use crate::state::item::Item;
use crate::state::item::slider_id::SliderId;
use crate::state::item::toggle_id::{ToggleId, toggle_label};
use crate::state::loadable::Loadable;
use crate::state::overlay::Overlay;
use crate::state::overlay::asked::Asked;
use crate::state::overlay::confirm::Confirm;
use crate::state::tab::Tab;
use std::time::Instant;

impl App {
    /// Does what a command says: a button, a palette entry or a key reaches it.
    pub fn run_command(&mut self, c: Command, now: Instant) {
        match c {
            Command::ToggleWifi => self.toggle(ToggleId::Wifi, now),
            Command::ToggleBluetooth => self.toggle(ToggleId::Bluetooth, now),
            Command::ToggleDnd => self.toggle(ToggleId::Dnd, now),
            Command::ToggleKeepAwake => self.toggle(ToggleId::KeepAwake, now),
            Command::ToggleNightLight => self.toggle(ToggleId::NightLight, now),
            Command::SetProfile(name) => {
                if let Loadable::Ready(p) = &mut self.data.profiles {
                    p.active = name.clone();
                }
                self.send_op(Op::SetProfile(name));
            }
            Command::Power(a) if a.needs_confirm() => {
                self.overlay = Overlay::Confirm(Confirm { action: Asked::Session(a), yes_focused: false });
            }
            Command::Power(a) => self.send_op(Op::Power(a)),
            // The menu's `confirm` is honoured, its countdown is not: the window is a deliberate place.
            Command::PowerEntry(i, _) if self.session.power.entry.get(i).is_some_and(|e| e.confirm) => {
                self.overlay = Overlay::Confirm(Confirm { action: Asked::Row(i), yes_focused: false });
            }
            Command::PowerEntry(i, _) => self.send_op(Op::PowerEntry(i)),
            Command::BatteryAsk(full) => self.send_op(Op::BatteryAsk(full)),
            Command::Open(e) => self.external = Some(e),
            Command::GoTab(t) => self.go_tab(t, now),
            Command::Setting(path) => self.land_on_setting(path, now),
            Command::ApplyDisplayProfile(name) => {
                // Applied on the next read: never on a stale state.
                self.go_tab(Tab::Displays, now);
                self.displays.queued_profile = Some(name);
                self.displays.queued_until = Some(now + displays::QUEUED_PROFILE_WAIT);
            }
        }
    }

    /// Flips a toggle. The new state is shown at once and the action is queued; reads of that
    /// domain are then ignored until the action is answered (see `pending`).
    pub(crate) fn toggle(&mut self, id: ToggleId, now: Instant) {
        let Some(on) = self.toggle_loadable(id).ready().copied() else {
            self.toast(format!("{}: unknown state", toggle_label(id)), true, now);
            return;
        };
        let op = match id {
            ToggleId::Wifi => {
                if let Loadable::Ready(n) = &mut self.data.network {
                    n.wifi_enabled = !on;
                }
                Op::SetWifi(!on)
            }
            ToggleId::Bluetooth => {
                if let Loadable::Ready(b) = &mut self.data.bluetooth {
                    b.powered = !on;
                }
                Op::SetBluetooth(!on)
            }
            ToggleId::Airplane => return self.toggle_airplane(on),
            ToggleId::Dnd => {
                self.data.dnd = Loadable::Ready(DndState { on: !on, until: None });
                Op::SetDnd(!on)
            }
            ToggleId::KeepAwake => {
                self.data.keep_awake = Loadable::Ready(Some(!on));
                Op::ToggleKeepAwake { now_on: !on }
            }
            ToggleId::NightLight => {
                self.data.night_quick = Loadable::Ready(Some(!on));
                Op::ToggleNightLight { now_on: !on }
            }
            // Shown only once the daemon has answered: the switch follows the next read.
            ToggleId::Shield => Op::ShieldToggle,
        };
        self.send_op(op);
    }

    /// A toggle's state as a `Loadable` (an unknown one reads as off; see `toggle_unknown`).
    pub fn toggle_loadable(&self, id: ToggleId) -> Loadable<bool> {
        self.toggle_read(id).map(|on| on.unwrap_or(false))
    }

    /// A toggle whose state was read and cannot be told: drawn as `·`, and pressed it still runs the toggle.
    pub fn toggle_unknown(&self, id: ToggleId) -> bool {
        matches!(self.toggle_read(id), Loadable::Ready(None))
    }

    /// Where each toggle's state is read from. `Ready(None)`: read, and it cannot be told.
    fn toggle_read(&self, id: ToggleId) -> Loadable<Option<bool>> {
        match id {
            ToggleId::Wifi => self.data.network.map(|n| Some(n.wifi_enabled)),
            ToggleId::Bluetooth => self.data.bluetooth.map(|b| Some(b.powered)),
            ToggleId::Dnd => self.data.dnd.map(|s| Some(s.on)),
            ToggleId::KeepAwake => self.data.keep_awake.map(|on| *on),
            ToggleId::Shield => network::shield::shield_loadable(&self.data.shield).map(|on| Some(*on)),
            ToggleId::NightLight => self.data.night_quick.map(|on| *on),
            ToggleId::Airplane => self.data.airplane.map(|a| Some(*a == Some(alpheus_common::radios::rfkill::airplane::Airplane::On))),
        }
    }

    /// Enter (or click) on the focused item.
    pub(crate) fn activate(&mut self, now: Instant) {
        match self.focused() {
            Some(Item::Toggle(ToggleId::Dnd)) => self.dnd_open(),
            Some(Item::Toggle(id)) => self.toggle(id, now),
            Some(Item::Button(c)) => self.run_command(c, now),
            Some(Item::Slider(SliderId::Node(id))) => self.set_default(id),
            Some(Item::DisplayProfiles) => self.profile_bar_activate(now),
            Some(Item::Output(name)) => self.open_panel(&name, now),
            Some(Item::NightLight) => displays::night_adjust(self, 1),
            Some(Item::BtDevice(mac)) => bluetooth::connect_toggle(self, &mac),
            Some(Item::Diag(item)) => self.diag_activate(item),
            Some(Item::ShieldDevice(id)) => self.send_op(Op::ShieldAllow(id)),
            Some(Item::Vpn(uuid)) => self.vpn_activate(&uuid),
            Some(Item::Wifi(ssid)) => self.wifi_activate(&ssid, now),
            Some(Item::WifiMore) => self.run_command(Command::Open(External::Network), now),
            Some(Item::WifiShare) => self.wifi_share(),
            Some(Item::WifiLogin) => self.send_op(Op::PortalLogin),
            Some(Item::Setting(item)) => self.settings_activate(&item),
            _ => {}
        }
    }

    /// -/+ or left/right arrows on the focused item.
    pub(crate) fn adjust(&mut self, dir: i32, now: Instant) {
        match self.focused() {
            Some(Item::Slider(id)) => self.nudge_slider(id, dir * STEP),
            Some(Item::Profile) => self.cycle_profile(dir, now),
            Some(Item::Toggle(ToggleId::Dnd)) if dir > 0 => self.dnd_open(),
            Some(Item::DisplayProfiles) => self.profile_bar_move(dir),
            Some(Item::NightLight) => displays::night_adjust(self, dir),
            Some(Item::Setting(item)) => self.settings_adjust(&item, dir),
            _ => {}
        }
    }

    /// Moves the energy profile one step along the machine's list and stops at its ends.
    fn cycle_profile(&mut self, dir: i32, now: Instant) {
        let Some(p) = self.data.profiles.ready() else { return };
        let Some(cur) = p.available.iter().position(|n| *n == p.active) else { return };
        let next = (cur as i32 + dir).clamp(0, p.available.len() as i32 - 1) as usize;
        if next != cur {
            let name = p.available[next].clone();
            self.run_command(Command::SetProfile(name), now);
        }
    }

    /// Closes a confirmation box; `yes` runs what it asked about.
    pub(crate) fn close_confirm(&mut self, yes: bool) {
        match std::mem::replace(&mut self.overlay, Overlay::None) {
            Overlay::Confirm(c) => {
                if yes {
                    match c.action {
                        Asked::Session(a) => self.send_op(Op::Power(a)),
                        Asked::Row(i) => self.send_op(Op::PowerEntry(i)),
                        ask @ (Asked::Setting { .. } | Asked::ResetPage(_) | Asked::Reset { .. }) => self.settings_confirmed(ask),
                    }
                }
            }
            Overlay::UnitConfirm { scope, unit, action, .. } => {
                if yes {
                    self.run_unit(scope, unit, action);
                }
            }
            other => self.overlay = other,
        }
    }
}
