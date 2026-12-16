//! The captive portal (`docs/features/bar.md`, the network module): one `Wi-Fi login needed` bubble per portal
//! episode, whose click opens the login page. A pure machine fed by the `NetState` the network
//! reader already produces; the wiring that carries out its orders is in `app.rs`.
//!
//! Never: open anything without the click, read or keep an SSID, a password or a link's name (the
//! URL is NetworkManager's own check address, kept only while in portal state), log the URL.
//!
//! See: docs/features/network.md.

use crate::features::notify::action;
use crate::features::notify::{Incoming, Urgency};
use crate::state::Feed;
use crate::system::{Link, NetState, Reach};

mod app;
mod config;
#[cfg(test)]
mod tests;

pub(crate) use app::{PortalApp, login, portal_request};
pub use config::NetworkConfig;
pub(crate) use config::check_network;

/// The address opened when NetworkManager reported no usable check URI.
pub const FALLBACK_URL: &str = "http://nmcheck.gnome.org/check_network_status.txt";

/// The page to open: the check URI, else `FALLBACK_URL`.
pub fn login_url(uri: Option<&str>) -> &str {
    uri.unwrap_or(FALLBACK_URL)
}

/// The notice of an episode: normal, until it is answered (`expire_ms: 0`), with one action, the
/// `default` one (a click on the bubble).
pub fn bubble(wifi: bool) -> Incoming {
    Incoming {
        app_name: "alpheus".into(),
        replaces_id: 0,
        summary: if wifi { "Wi-Fi login needed" } else { "Network login needed" }.into(),
        body: "Click to open the login page".into(),
        actions: action("default", "Open").into_iter().collect(),
        urgency: Urgency::Normal,
        expire_ms: 0,
        desktop_entry: None,
        category: None,
        transient: false,
        resident: false,
        tag: Some("portal".into()),
    }
}

/// What the network's state asks of the Wi-Fi detail, read by `live_with`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PortalAsk {
    /// A portal and an opener in `[network] portal`: the `Log in…` row.
    pub login: bool,
    /// A portal or limited connectivity: opening the detail asks NetworkManager to check again.
    pub recheck: bool,
}

impl PortalAsk {
    pub fn of(net: &Feed<NetState>, config: &NetworkConfig) -> PortalAsk {
        let reach = match net {
            Feed::Ready(NetState::Online { reach, .. }) => Some(reach),
            _ => None,
        };
        let portal = matches!(reach, Some(Reach::Portal { .. }));
        PortalAsk { login: portal && !config.portal.is_empty(), recheck: portal || matches!(reach, Some(Reach::Limited)) }
    }
}

/// What the machine asks of its wiring.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Order {
    /// Show the episode's bubble; `wifi`: the primary link is a Wi-Fi.
    Bubble { wifi: bool },
    /// Close the bubble with this id: the portal is over.
    Close(u32),
}

/// The portal state of the network: which episode it is in, and whether its bubble was given.
#[derive(Debug)]
pub struct Portal {
    /// The opener's argv (`[network] portal`); empty: nothing is ever ordered.
    argv: Vec<String>,
    /// No bubble was given in this episode yet.
    armed: bool,
    /// A bubble due while the notification server did not hold its name: `wifi`.
    owed: Option<bool>,
    /// The bubble on screen.
    shown: Option<u32>,
    /// The state is 2 now.
    in_portal: bool,
    /// The last check URI seen in this episode.
    uri: Option<Box<str>>,
}

impl Portal {
    pub fn new(cfg: &NetworkConfig) -> Portal {
        Portal { argv: cfg.portal.clone(), armed: true, owed: None, shown: None, in_portal: false, uri: None }
    }

    /// A network state (None: the feed is down, which says nothing). `serving`: alpheus's
    /// notification server holds its name.
    pub fn net(&mut self, net: Option<&NetState>, serving: bool) -> Vec<Order> {
        if self.argv.is_empty() {
            return Vec::new();
        }
        match net {
            None => Vec::new(),
            Some(NetState::Absent | NetState::Offline) => {
                self.end();
                self.shown.take().map(Order::Close).into_iter().collect()
            }
            Some(NetState::Online { link, reach, connectivity, .. }) => match connectivity {
                2 => self.portal(*link == Link::Wifi, reach, serving),
                4 => {
                    self.end();
                    self.shown.take().map(Order::Close).into_iter().collect()
                }
                _ => {
                    self.in_portal = false;
                    Vec::new()
                }
            },
        }
    }

    fn end(&mut self) {
        self.armed = true;
        self.owed = None;
        self.in_portal = false;
        self.uri = None;
    }

    fn portal(&mut self, wifi: bool, reach: &Reach, serving: bool) -> Vec<Order> {
        self.in_portal = true;
        if let Reach::Portal { uri } = reach {
            self.uri = uri.clone();
        }
        if !self.armed {
            return Vec::new();
        }
        self.armed = false;
        if serving {
            vec![Order::Bubble { wifi }]
        } else {
            self.owed = Some(wifi);
            Vec::new()
        }
    }

    /// The server took its name: an owed bubble is given while the state is still 2.
    pub fn serving(&mut self) -> Vec<Order> {
        if !self.in_portal {
            return Vec::new();
        }
        self.owed.take().map(|wifi| Order::Bubble { wifi }).into_iter().collect()
    }

    /// The server gave the bubble this id (0: a rule dropped it, nothing is kept).
    pub fn bubble_given(&mut self, id: u32) {
        self.shown = (id != 0).then_some(id);
    }

    /// A click on notification `id`: the command that opens the page when it is the episode's bubble.
    pub fn clicked(&mut self, id: u32) -> Option<Vec<String>> {
        if self.shown != Some(id) {
            return None;
        }
        self.shown = None;
        self.command()
    }

    /// The command of the `Log in…` row: only while the state is 2.
    pub fn login(&self) -> Option<Vec<String>> {
        if self.in_portal { self.command() } else { None }
    }

    fn command(&self) -> Option<Vec<String>> {
        if self.argv.is_empty() {
            return None;
        }
        let mut argv = self.argv.clone();
        argv.push(login_url(self.uri.as_deref()).to_string());
        Some(argv)
    }
}
