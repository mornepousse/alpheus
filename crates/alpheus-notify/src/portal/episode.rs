//! `Portal`, the machine that gives one bubble per portal episode.

use crate::portal::{login::login_url, order::Order};
use alpheus_common::exec::argv::Argv;
use alpheus_config::modules::network_config::NetworkConfig;
use alpheus_sources::network::{link::Link, net_state::NetState, reach::Reach};

/// The portal state of the network: which episode it is in, and whether its bubble was given.
#[derive(Debug)]
pub struct Portal {
    /// The opener (`[network] portal`); None: nothing is ever ordered.
    argv: Option<Argv>,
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
        if self.argv.is_none() {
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
    pub fn clicked(&mut self, id: u32) -> Option<Argv> {
        if self.shown != Some(id) {
            return None;
        }
        self.shown = None;
        self.command()
    }

    /// The command of the `Log in…` row: only while the state is 2.
    pub fn login(&self) -> Option<Argv> {
        if self.in_portal { self.command() } else { None }
    }

    /// The opener with the login page as its last argument.
    fn command(&self) -> Option<Argv> {
        let opener = self.argv.as_ref()?;
        let url = login_url(self.uri.as_deref()).to_string();
        Argv::new(opener.as_slice().iter().cloned().chain([url]).collect()).ok()
    }
}
