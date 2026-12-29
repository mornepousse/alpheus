//! The Wi-Fi list of the Network tab: the networks in range, one item each, and `More…`.
//! Each joins with the quick panel's own `nmcli` line for its kind (`quick_argv::wifi_enter_argv`); `More…` opens the
//! network tool.
//!
//! The list is read when the tab is shown and after an action, never on its period (`Domain::on_period`),
//! and one rescan is asked when the tab is shown (`App::go_tab`). A new password network is joined in
//! the window (`nmcli --ask`, a foreground command): the control center never takes a password
//! itself. A name nmcli would misread (`quick_argv::refused`) has no Enter action, as in the panel.
//!
//! Never:
//! - run `nmcli` here (the worker does) or a rescan on a read;
//! - put an SSID in a log line; draw (`views/network/mod.rs` does, from `App::wifi_items`).
//!
//! See: docs/features/control-center.md.

use crate::app::center::App;
use crate::app::center::run::foreground::Foreground;
use crate::run::worker::op::Op;
use crate::state::item::Item;
use crate::state::loadable::Loadable;
use crate::state::tab::Tab;
use alpheus_common::backends::network::wifi::WifiNetwork;
use alpheus_common::backends::network::wifi::enter::Enter;
use alpheus_common::backends::network::wifi::enter_owned::WifiEnterOwned;
use alpheus_common::radios::quick_argv::{WifiEnter, share_argv, wifi_enter_argv};
use std::time::Instant;

/// A network's name as shown: lossy UTF-8, cleaned like any text from outside.
pub fn label(ssid: &[u8]) -> String {
    alpheus_common::text::clean_line(&String::from_utf8_lossy(ssid), 64)
}

/// The toast of an action that went through.
pub(in crate::app) fn enter_message(e: &WifiEnterOwned) -> String {
    match e {
        WifiEnterOwned::Disconnect { .. } => "Wi-Fi: disconnected".into(),
        WifiEnterOwned::Saved { .. } | WifiEnterOwned::Open { .. } => "Wi-Fi: connected".into(),
    }
}

impl App {
    /// The networks shown: none with the radio off or while the list has not read, and only those that
    /// pass the search.
    pub(super) fn wifi_list(&self) -> Vec<&WifiNetwork> {
        if matches!(self.data.network, Loadable::Ready(ref n) if !n.wifi_enabled) {
            return Vec::new();
        }
        match &self.data.wifi {
            Loadable::Ready(v) => v.iter().filter(|n| self.matches_search(&label(&n.ssid))).collect(),
            _ => Vec::new(),
        }
    }

    /// One item per network, then `Share network` (the connected one has a profile and the QR
    /// program is beside this one), `Log in…` (behind a portal), and `More…`.
    pub(super) fn wifi_items(&self) -> Vec<Item> {
        let mut v: Vec<Item> = self.wifi_list().into_iter().map(|n| Item::Wifi(n.ssid.clone())).collect();
        if self.wifi_share_uuid().is_some() {
            v.push(Item::WifiShare);
        }
        if matches!(self.data.portal, Loadable::Ready(true)) {
            v.push(Item::WifiLogin);
        }
        v.push(Item::WifiMore);
        v
    }

    /// The profile of the connected network, when the QR program can show it.
    fn wifi_share_uuid(&self) -> Option<&str> {
        self.wifi_share.as_ref()?;
        self.data.wifi.ready()?.iter().find(|n| n.active)?.saved.as_deref()
    }

    /// Enter on `Share network`: the QR program with the panel's line, started detached.
    pub(crate) fn wifi_share(&mut self) {
        let (Some(program), Some(uuid)) = (self.wifi_share.as_deref(), self.wifi_share_uuid()) else { return };
        let argv = share_argv(program, uuid);
        self.send_op(Op::WifiShare(argv));
    }

    /// Enter on a network: the panel's command for its kind, or the window for a new password network.
    pub(crate) fn wifi_activate(&mut self, ssid: &[u8], now: Instant) {
        let Some(n) = self.data.wifi.ready().and_then(|v| v.iter().find(|n| n.ssid == ssid)) else { return };
        match n.enter() {
            Enter::Run(e) => self.send_op(Op::WifiEnter(e)),
            Enter::Ask(ssid) => self.queue_foreground(Foreground {
                argv: wifi_enter_argv(WifiEnter::Secured { ssid: &ssid }),
                intro: Some("NetworkManager asks for the password below.".into()),
                tab: Tab::Network,
            }),
            Enter::Unsupported => self.toast("Wi-Fi: choose this network with More…".into(), false, now),
            Enter::Nothing => {}
        }
    }
}
