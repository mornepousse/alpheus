//! The Wi-Fi detail's list: the networks and their sort, what Enter does on each, the picks and the
//! lines.
//!
//! Never: write a byte of the password, run a command, panic. Same guardrails as `mod.rs`.

use super::kind::Kind;
use super::network::Network;
use super::pick::Pick;
use super::rows::{hidden, label};
use super::{NETWORKS_MAX, NO_NETWORKS, OFF_NOTE, SEARCHING, WAITING, Wifi};
use crate::layout::line::Line;
use alpheus_common::backends::network::wifi::security::WifiSecurity;
use alpheus_common::backends::network::wifi_enter::EnterView;
use alpheus_common::backends::network::wifi_enter::kind::{EnterKind, enter_kind};
use alpheus_config::panels::quick_config::QuickConfig;
use alpheus_sources::network::portal_ask::PortalAsk;
use alpheus_sources::network::wifi::access_point::AccessPoint;
use alpheus_sources::network::wifi::security::Security;
use std::cmp::Reverse;

impl Wifi {
    /// The detail's networks: one per SSID, at its strongest access point;
    /// the connected network is included even when the list misses it, and so is the open field's
    /// for `FIELD_KEPT` once the list misses it; hidden ones are left out. The order is the
    /// connected one, then the saved ones by signal, then the others by signal (then by label), cut
    /// to `NETWORKS_MAX`. Empty with the radio off.
    pub fn networks(&self) -> Vec<Network> {
        let Some(d) = self.device() else { return Vec::new() };
        if !self.enabled() {
            return Vec::new();
        }
        let connected = self.connected().map(|a| a.ssid.as_slice());
        let mut best: Vec<&AccessPoint> = Vec::new();
        // The access points read (`iter().flatten()` yields nothing when they were not read), then the
        // connected one, so that it is listed even when the list misses it.
        for ap in d.access_points.iter().flatten().chain(self.connected()) {
            if hidden(&ap.ssid) {
                continue;
            }
            match best.iter_mut().find(|b| b.ssid == ap.ssid) {
                Some(b) if ap.strength > b.strength => *b = ap,
                Some(_) => {}
                None => best.push(ap),
            }
        }
        if let Some(f) = &self.field
            && !best.iter().any(|b| b.ssid == f.ap.ssid)
        {
            best.push(&f.ap);
        }
        let saved = |ssid: &[u8]| d.saved.iter().flatten().find(|s| s.ssid == ssid).map(|s| s.uuid.clone());
        let mut v: Vec<Network> = best
            .into_iter()
            .map(|ap| Network {
                ssid: ap.ssid.clone(),
                label: label(&ap.ssid),
                strength: ap.strength,
                security: ap.security,
                saved: saved(&ap.ssid),
                connected: connected == Some(ap.ssid.as_slice()),
            })
            .collect();
        // Each network's sort key is a tuple, compared field by field: `false` sorts before `true`,
        // so the connected and then the saved come first; `Reverse` puts the strongest first.
        v.sort_by(|a, b| {
            (!a.connected, a.saved.is_none(), Reverse(a.strength), &a.label, &a.ssid).cmp(&(
                !b.connected,
                b.saved.is_none(),
                Reverse(b.strength),
                &b.label,
                &b.ssid,
            ))
        });
        v.truncate(NETWORKS_MAX);
        v
    }

    /// What Enter does on `n`: by its state first (connected, saved), then by whether nmcli can take
    /// its SSID, then by its security.
    pub fn kind(&self, n: &Network) -> Kind {
        let security = match n.security {
            Security::Open => WifiSecurity::Open,
            Security::Psk => WifiSecurity::Psk,
            Security::Enterprise | Security::Other => WifiSecurity::Other,
        };
        match enter_kind(&EnterView::new(n.connected, n.saved.is_some(), &n.ssid, security)) {
            EnterKind::Connected => Kind::Connected(self.device().and_then(|d| d.active_uuid.clone())),
            // The view said `saved` only for a `Some`: the `else` cannot happen.
            EnterKind::Saved => n.saved.clone().map_or(Kind::Unsupported, Kind::Saved),
            EnterKind::Open => Kind::Open,
            EnterKind::Secured => Kind::Secured,
            EnterKind::Unsupported => Kind::Unsupported,
        }
    }

    /// The picks in order: the networks (the field under its own), then `More…` when shown.
    pub(super) fn picks(&self, nets: &[Network], config: &QuickConfig) -> Vec<Pick> {
        let mut v = Vec::new();
        for n in nets {
            v.push(Pick::Network(n.ssid.clone()));
            if self.field.as_ref().is_some_and(|f| f.ap.ssid == n.ssid) {
                v.push(Pick::Password);
            }
        }
        if self.login {
            v.push(Pick::Login);
        }
        if crate::panel::more::wifi(config).shown() {
            v.push(Pick::More);
        }
        v
    }

    /// Before each use: with no device the detail closes; the selection goes back on a pick that
    /// exists (the first one when its own went; none while the list is being waited for).
    pub fn fit(&mut self, config: &QuickConfig, ask: PortalAsk) {
        (self.login, self.recheck) = (ask.login, ask.recheck);
        if !self.shows() {
            // The detail opened before the state: it waits for it, closing only on a state without a device.
            if !self.awaiting {
                self.close_detail();
            }
            return;
        }
        if !self.open {
            return;
        }
        let nets = self.networks();
        if self.field.as_ref().is_some_and(|f| !nets.iter().any(|n| n.ssid == f.ap.ssid)) {
            self.field = None;
        }
        // Searching (the list not read yet, no network known): the selection waits for the list,
        // never left on `More…` once it arrives.
        let searching = nets.is_empty() && self.enabled() && self.device().is_some_and(|d| d.access_points.is_none());
        let was_searching = self.searching;
        self.searching = searching;
        if was_searching
            && !searching
            && self.pick == Pick::More
            && let Some(first) = nets.first()
        {
            self.pick = Pick::Network(first.ssid.clone());
        }
        let picks = self.picks(&nets, config);
        if !picks.contains(&self.pick) {
            self.pick = if searching { Pick::None } else { picks.into_iter().next().unwrap_or_default() };
        }
    }

    /// The detail's lines: its header, a separator, the networks (or a note), and `More…` after a
    /// separator when configured.
    pub fn lines(&self, config: &QuickConfig) -> Vec<Line> {
        let mut v = vec![Line::WifiHeader, Line::Separator];
        if self.awaiting {
            v.push(Line::WifiNote(WAITING));
            return v;
        }
        let nets = self.networks();
        let listed = self.device().is_some_and(|d| d.access_points.is_some());
        if !self.enabled() {
            v.push(Line::WifiNote(OFF_NOTE));
        } else if nets.is_empty() {
            v.push(Line::WifiNote(if listed { NO_NETWORKS } else { SEARCHING }));
        } else {
            for (i, n) in nets.iter().enumerate() {
                v.push(Line::Network(i));
                if self.field.as_ref().is_some_and(|f| f.ap.ssid == n.ssid) {
                    v.push(Line::Password);
                }
            }
        }
        let more = crate::panel::more::wifi(config).shown();
        if self.login || more {
            v.push(Line::Separator);
        }
        if self.login {
            v.push(Line::PortalLogin);
        }
        if more {
            v.push(Line::WifiMore);
        }
        v
    }

    /// Whether `line` is the selected one (`nets` is `networks()`, which the caller already has).
    pub fn is_selected(&self, line: Line, nets: &[Network]) -> bool {
        match (line, &self.pick) {
            (Line::Network(i), Pick::Network(s)) => nets.get(i).is_some_and(|n| n.ssid == *s),
            (Line::PortalLogin, Pick::Login) | (Line::WifiMore, Pick::More) | (Line::Password, Pick::Password) => true,
            _ => false,
        }
    }
}
