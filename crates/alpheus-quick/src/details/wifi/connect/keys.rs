//! The Wi-Fi detail's keys and clicks, from moving over the list to sharing a QR code.
//!
//! Enter on a network asks for the nmcli command of its kind; the connected one can be shared as a QR code.
//!
//! Never: write a byte of the password, run a command, panic. Same guardrails as `wifi/mod.rs`.

use crate::details::wifi::field::Field;
use crate::details::wifi::kind::Kind;
use crate::details::wifi::network::Network;
use crate::details::wifi::pick::Pick;
use crate::details::wifi::rows::{SHARE_TAG, tag_columns};
use crate::details::wifi::secret::Secret;
use crate::details::wifi::{Wifi, run_more};
use crate::layout::line::Line;
use crate::panel::quick::{moved, nav};
use crate::panel::quick_action::QuickAction;
use alpheus_bar::input::button::Button;
use alpheus_common::exec::argv::Argv;
use alpheus_common::radios::quick_argv::share_argv;
use alpheus_common::radios::quick_argv::{WifiEnter, wifi_enter_argv};
use alpheus_config::panels::quick_config::QuickConfig;
use alpheus_sources::network::wifi::access_point::AccessPoint;
use alpheus_surface::keys::key::Key;
use std::time::Instant;

impl Wifi {
    /// Keys in the detail: ↑ ↓ Home End over the networks and `More…` (never wrapping), Enter acts,
    /// Escape or ← go back to the rows. The open field takes them first (`field_key`).
    pub fn key(&mut self, config: &QuickConfig, k: Key, now: Instant) -> QuickAction {
        if self.field.is_some() {
            return self.field_key(config, k, now);
        }
        let nets = self.networks();
        let picks = self.picks(&nets, config);
        let at = picks.iter().position(|p| *p == self.pick);
        match k {
            Key::Escape | Key::Left => {
                self.close_detail();
                return QuickAction::Redraw;
            }
            Key::Enter => return self.activate(config, &nets, now),
            Key::Char('s') => return self.share_picked(&nets),
            _ => {}
        }
        let Some(to) = nav(k, at, picks.len()) else { return QuickAction::Nothing };
        match picks.into_iter().nth(to) {
            Some(pick) => moved(&mut self.pick, pick),
            None => QuickAction::Nothing,
        }
    }

    /// Enter on the selection: `More…` runs, a network is entered, the password row does nothing
    /// (Enter in the field is `field_key`'s).
    fn activate(&mut self, config: &QuickConfig, nets: &[Network], now: Instant) -> QuickAction {
        match self.pick.clone() {
            Pick::Login => QuickAction::PortalLogin,
            Pick::More => run_more(config),
            Pick::Network(ssid) => match nets.iter().find(|n| n.ssid == ssid) {
                Some(n) => self.enter(config, n, now),
                None => QuickAction::Nothing,
            },
            Pick::None | Pick::Password => QuickAction::Nothing,
        }
    }

    /// Enter on `n`: the exact nmcli command for its kind, the attempt it
    /// starts followed; the password field for a new secured one; `More…` chosen for one the panel
    /// does not handle. One attempt at a time: only `More…` goes on meanwhile.
    // one row per kind of network: each case reads on its own.
    #[expect(clippy::match_same_arms, reason = "each arm names its own case, kept apart to be read")]
    fn enter(&mut self, config: &QuickConfig, n: &Network, now: Instant) -> QuickAction {
        let kind = self.kind(n);
        if self.attempt.is_some() && kind != Kind::Unsupported {
            return QuickAction::Nothing;
        }
        match kind {
            Kind::Connected(Some(uuid)) => {
                QuickAction::Run { argv: wifi_enter_argv(WifiEnter::Disconnect { uuid: &uuid }), what: "wifi disconnect".into() }
            }
            Kind::Connected(None) => QuickAction::Nothing,
            Kind::Saved(uuid) => {
                self.begin(&n.ssid, false, now);
                QuickAction::Run { argv: wifi_enter_argv(WifiEnter::Saved { uuid: &uuid }), what: "wifi connect (saved)".into() }
            }
            Kind::Open => match std::str::from_utf8(&n.ssid) {
                Ok(ssid) => {
                    let action = QuickAction::Run { argv: wifi_enter_argv(WifiEnter::Open { ssid }), what: "wifi connect (open)".into() };
                    self.begin(&n.ssid, true, now);
                    action
                }
                Err(_) => QuickAction::Nothing,
            },
            Kind::Secured => {
                let ap = AccessPoint { ssid: n.ssid.clone(), strength: n.strength, security: n.security };
                self.field = Some(Field { ap, secret: Secret::new(), overflow: false, missing: None });
                self.pick = Pick::Password;
                QuickAction::Redraw
            }
            Kind::Unsupported if crate::panel::more::wifi(config).shown() => {
                self.pick = Pick::More;
                QuickAction::Redraw
            }
            Kind::Unsupported => QuickAction::Nothing,
        }
    }

    /// A press on a detail line (the left button only): a network is chosen and entered; `More…`
    /// runs; the header goes back. A press anywhere but the field closes it.
    pub fn press(&mut self, config: &QuickConfig, line: Line, x: u16, b: Button, now: Instant) -> QuickAction {
        if b != Button::Left {
            return QuickAction::Nothing;
        }
        if line != Line::Password {
            self.close_field();
        }
        match line {
            Line::WifiHeader => {
                self.close_detail();
                QuickAction::Redraw
            }
            Line::Network(i) => {
                let nets = self.networks();
                let Some(n) = nets.get(i) else { return QuickAction::Nothing };
                if tag_columns(crate::panel::quick::WIDTH + 2).contains(&x)
                    && let Some(share) = self.share_shown(n)
                {
                    self.pick = Pick::Network(n.ssid.clone());
                    return share;
                }
                let before = self.pick.clone();
                self.pick = Pick::Network(n.ssid.clone());
                let a = self.enter(config, n, now);
                if a == QuickAction::Nothing && self.pick != before { QuickAction::Redraw } else { a }
            }
            Line::PortalLogin => {
                self.pick = Pick::Login;
                QuickAction::PortalLogin
            }
            Line::WifiMore => {
                self.pick = Pick::More;
                run_more(config)
            }
            _ => QuickAction::Nothing,
        }
    }

    /// Sharing `n` as a QR code: the program is there and `n` is the connection that is up, under a uuid
    /// the program would accept (`valid_uuid`: nothing else reaches its argument list).
    pub(in crate::details::wifi) fn share_of(&self, n: &Network) -> Option<QuickAction> {
        let program = self.share.as_deref()?;
        let uuid = self.device()?.active_uuid.as_deref().filter(|u| n.connected && alpheus_common::backends::network::valid_uuid(u))?;
        // The program's path and the network's UUID, read at run time: checked here.
        let argv = Argv::new(share_argv(program, uuid)).ok()?;
        Some(QuickAction::RunAndClose { argv, what: "wifi share".into() })
    }

    /// `share_of`, only while the `share` tag is the one drawn: under a `…` or a `failed` the row
    /// is not a share button.
    fn share_shown(&self, n: &Network) -> Option<QuickAction> {
        if self.tag(n).0 == SHARE_TAG { self.share_of(n) } else { None }
    }

    /// `s` on the picked network: its QR code when it can be shared, else nothing.
    fn share_picked(&self, nets: &[Network]) -> QuickAction {
        let Pick::Network(ssid) = &self.pick else { return QuickAction::Nothing };
        nets.iter().find(|n| n.ssid == *ssid).and_then(|n| self.share_shown(n)).unwrap_or(QuickAction::Nothing)
    }
}
