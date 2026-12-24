//! The portal on the daemon: what the machine ordered, carried out. The bubble goes through the
//! notification server like any other (rules and do-not-disturb apply); the opener is spawned
//! through the executor, only by a click on the bubble or on the Wi-Fi detail's `Log in…`.
//!
//! Never: open anything on a state alone, log the URL, the opener's arguments or a link's name
//! (the log lines are two fixed words and the executor's error word).
//!
//! See: docs/features/bar.md (the network module).

use crate::shell::popup::popup_close::PopupClose;
use crate::wayland::App;
use alpheus_bar::state::msg::Msg;
use alpheus_base::log::{exec_word, write as log};
use alpheus_common::exec::executor::Executor;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_config::bar::bar_config::BarConfig;
use alpheus_notify::portal::{episode::Portal, order::Order};

/// The portal's object on the `App`.
pub(crate) struct PortalApp {
    machine: Portal,
}

/// The refusal of `portal login` outside the portal state.
const NO_PAGE: &str = "no login page";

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

/// Spawns the opener; the log line is a fixed word and, when it could not start, the executor's.
pub(super) fn run(argv: &[String], exec: &dyn Executor) -> String {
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

/// `portal login` (`shell/socket/glue/mod.rs`).
pub(crate) fn portal_request(app: &mut App, _request: &Request) -> Reply {
    app.portal.request(&*app.exec)
}
