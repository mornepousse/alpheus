//! The portal on the daemon: what the machine ordered, carried out. The bubble goes through the
//! notification server like any other (rules and do-not-disturb apply); the opener is spawned
//! through the executor, only by a click on the bubble or on the Wi-Fi detail's `Log in…`.
//!
//! Never: open anything on a state alone, log the URL, the opener's arguments or a link's name
//! (the log lines are two fixed words and the executor's error word).
//!
//! See: docs/features/bar.md (the network module).

use super::{Order, Portal, bubble};
use crate::config::BarConfig;
use crate::features::notify::CloseReason;
use crate::log::{exec_word, write as log};
use crate::popup::PopupClose;
use crate::session_bus::notifications::minute_now;
use crate::state::Msg;
use crate::wayland::App;
use alpheus_common::exec::Executor;
use alpheus_common::launcher_ipc::{Reply, Request};
use std::time::Instant;

/// The portal's object on the `App`.
pub(crate) struct PortalApp {
    machine: Portal,
}

impl PortalApp {
    pub(crate) fn new(config: &BarConfig) -> PortalApp {
        PortalApp { machine: Portal::new(&config.network) }
    }

    /// A message of the bar: the network's state, or the notification server taking its name.
    pub(crate) fn feed(&mut self, m: &Msg, serving: bool) -> Vec<Order> {
        match m {
            Msg::Network(net) => self.machine.net(net.as_ref(), serving),
            Msg::Notifications(v) if v.serving => self.machine.serving(),
            _ => Vec::new(),
        }
    }

    /// The server gave the episode's bubble this id.
    pub(crate) fn given(&mut self, id: u32) {
        self.machine.bubble_given(id);
    }

    /// A click on notification `id`: opens the login page when it is the episode's bubble.
    pub(crate) fn clicked(&mut self, id: u32, exec: &dyn Executor) {
        if let Some(cmd) = self.machine.clicked(id) {
            log(&run(&cmd, exec));
        }
    }

    /// The Wi-Fi detail's `Log in…`: opens the login page while the state is a portal.
    pub(crate) fn open(&self, exec: &dyn Executor) {
        if let Some(cmd) = self.machine.login() {
            log(&run(&cmd, exec));
        }
    }

    /// `portal login` from the control center: opens the page as the bubble's click does, while the
    /// state is a portal; else `no login page`, and nothing runs.
    pub(crate) fn request(&self, exec: &dyn Executor) -> Reply {
        match self.machine.login() {
            Some(cmd) => {
                log(&run(&cmd, exec));
                Reply::Done
            }
            None => Reply::Error(NO_PAGE.into()),
        }
    }
}

/// The refusal of `portal login` outside the portal state.
const NO_PAGE: &str = "no login page";

/// Spawns the opener; the log line is a fixed word and, when it could not start, the executor's.
fn run(argv: &[String], exec: &dyn Executor) -> String {
    let Some((program, args)) = argv.split_first() else { return "portal: open could not start (not found)".into() };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match exec.spawn(program, &args) {
        Ok(()) => "portal: open".into(),
        Err(e) => format!("portal: open could not start ({})", exec_word(&e)),
    }
}

/// The Wi-Fi detail's `Log in…`: the opener runs as the bubble's click runs it, then the panel goes.
pub(crate) fn login(app: &mut App) {
    app.portal.open(&*app.exec);
    app.popup_close(PopupClose::Activated);
}

impl App {
    /// A message of the bar, before the bar keeps it: the portal machine's orders, carried out.
    pub(crate) fn portal_feed(&mut self, m: &Msg) {
        let serving = self.notifications().is_some_and(|n| n.held());
        for order in self.portal.feed(m, serving) {
            let now = Instant::now();
            match order {
                Order::Bubble { wifi } => {
                    // 0: a rule dropped it, nothing is kept.
                    let mut id = 0;
                    self.notify_act(|s| {
                        s.act(|c| {
                            id = c.notify(bubble(wifi), now, minute_now());
                            c.take_effects()
                        });
                    });
                    self.portal.given(id);
                }
                Order::Close(id) => self.notify_act(|s| s.act(|c| c.close(id, CloseReason::Closed, now))),
            }
        }
    }
}

/// `portal login` (`features/launcher/socket_glue/mod.rs`).
pub(crate) fn portal_request(app: &mut App, _request: &Request) -> Reply {
    app.portal.request(&*app.exec)
}

#[cfg(test)]
mod tests;
