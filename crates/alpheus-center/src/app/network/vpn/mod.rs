//! VPN profiles in the Network tab: the saved `vpn` and WireGuard profiles of the quick panel's
//! VPN row, one item each; Enter brings a profile up or down with the panel's own line
//! (`quick_argv::vpn_argv`). The section is hidden without a profile.
//!
//! Never: run `nmcli` (the worker does); put a profile's name in a log line.
//!
//! See: docs/features/control-center.md.

use crate::app::App;
use crate::run::worker::op::Op;
use crate::state::item::Item;
use crate::state::loadable::Loadable;

impl App {
    /// One item per profile, in the order read (active first, then by name).
    pub(super) fn vpn_items(&self) -> Vec<Item> {
        match &self.data.vpn {
            Loadable::Ready(v) => v.iter().map(|p| Item::Vpn(p.uuid.clone())).collect(),
            _ => Vec::new(),
        }
    }

    /// Enter on a profile: the other state, shown at once, then the worker runs the line.
    pub(crate) fn vpn_activate(&mut self, uuid: &str) {
        let Loadable::Ready(list) = &mut self.data.vpn else { return };
        let Some(p) = list.iter_mut().find(|p| p.uuid == uuid) else { return };
        p.active = !p.active;
        let op = Op::Vpn { uuid: uuid.to_string(), up: p.active };
        self.send_op(op);
    }

    /// The toast of a profile brought up or down; none when it left the list meanwhile.
    pub(crate) fn vpn_message(&self, uuid: &str, up: bool) -> Option<String> {
        let p = self.data.vpn.ready()?.iter().find(|p| p.uuid == uuid)?;
        Some(format!("VPN {}: {}", p.name, if up { "on" } else { "off" }))
    }
}

#[cfg(test)]
mod tests;
