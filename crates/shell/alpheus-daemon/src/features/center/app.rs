//! The managed window on the daemon: the `center` verb answered and the terminal's pidfd watched.
//!
//! The pidfd is on the event loop, and what its end leads to is decided here; `launcher.toml` is
//! read again at each press.
//! See: docs/features/control-center.md

use super::Setup;
use crate::wayland::App;
use alpheus_bar::input::actions::{self, ClickAction};
use alpheus_bar::state::feed::Feed;
use alpheus_common::exec::path_dirs::path_dirs;
use alpheus_common::exec::scope::spawner;
use alpheus_common::paths;
use alpheus_config::launcher::launcher_config::{LauncherConfig, config_path};
use alpheus_ipc::center_control;
use alpheus_ipc::config::terminals::window::TermColors;
use alpheus_ipc::launcher_ipc::reply::Reply;
use alpheus_ipc::launcher_ipc::request::Request;
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::{Interest, Mode, PostAction};

impl App {
    /// A bar click's action: a command run as written, or the managed window asked as
    /// `alpheus-launch --center` would.
    pub(crate) fn run_action(&mut self, action: Option<ClickAction>) {
        match action {
            // Not a bar click (a bubble's tab, a verb): its failure is only logged.
            Some(ClickAction::Run(argv)) => drop(actions::run::run(self.exec.as_ref(), &argv)),
            Some(ClickAction::Center(ask)) => drop(self.center_verb(&Request::Center(ask))),
            None => {}
        }
    }

    /// `alpheus-launch --center` (`shell/socket/glue/mod.rs`): the press, then the terminal's end
    /// put on the loop when one was started. Done; an error only when the terminal did not start.
    pub(crate) fn center_verb(&mut self, request: &Request) -> Reply {
        let Request::Center(ask) = request else { return Reply::Done };
        let (config, ..) = LauncherConfig::load_over(&config_path(&paths::config_dir()), &self.settings.saved.launcher);
        let dir = center_control::token::dir();
        let r = &self.roles;
        let colors = Some(TermColors { background: r.popup_bg, foreground: r.fg, selection: r.selection });
        let setup = Setup {
            exec: self.exec.as_ref(),
            dir: &dir,
            spawner: spawner(&paths::runtime_dir()),
            path_dirs: &path_dirs(|k| std::env::var_os(k)),
            terminal: &config.terminal,
            focus: &config.focus,
            colors,
            now: std::time::Instant::now(),
        };
        let compositor = match &self.bar.compositor {
            Feed::Ready(c) => Some(c),
            _ => None,
        };
        let reply = self.center.press(&setup, ask, compositor);
        let serving = self.notifications().is_some_and(|n| n.held());
        let out = self.center.notice(&mut self.config_errors, serving);
        self.map_config_errors(out);
        // A terminal let go while it ran: its watch goes first, so a late end finds nobody.
        for stale in self.center.take_stale_watches() {
            if let Some(handle) = self.loop_handle.as_ref() {
                handle.remove(stale);
            }
        }
        if let (Some(handle), Some((fd, name))) = (self.loop_handle.clone(), self.center.exit_fd_to_watch()) {
            let source = Generic::new(fd, Interest::READ, Mode::Level);
            // The callback names its own terminal: a retired one's end reaps that one, not the current.
            if let Ok(token) = handle.insert_source(source, move |_, _, app: &mut App| Ok(app.center_ended(&name))) {
                self.center.set_watch(token);
            }
        }
        // No loop or no descriptor: nobody can hear its end, so it is let go (it runs on).
        self.center.unwatched(&dir);
        reply
    }

    /// The terminal's pidfd turned readable: it has ended. Its files go and the watch with this
    /// answer; a wake-up that finds it still running keeps the watch.
    fn center_ended(&mut self, name: &str) -> PostAction {
        if self.center.ended(&center_control::token::dir(), name) { PostAction::Remove } else { PostAction::Continue }
    }
}
