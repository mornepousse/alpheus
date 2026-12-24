//! The control center the daemon manages (`alpheus --managed <token>`): it serves a control socket
//! for the daemon's `show` lines and holds a busy lock while a child tool runs, so a reflex press
//! never closes a window with a tool in it.
//!
//! Never:
//! - add a thread, a timer or a poll: the socket is served once per turn, on the `TURN` wait the
//!   loop already has;
//! - fail the window for the socket: a socket that cannot be bound leaves a control center that
//!   works and is merely never asked anything;
//! - log a word of a request.
//!
//! See: docs/features/control-center.md, docs/decisions.md.

use super::{Flow, Front};
use crate::app::center::App;
use crate::backends::Displays;
use crate::diagnostics::query::preset::Preset;
use crate::run::worker::request::Request;
use crate::run::worker::update::Update;
use crate::state::intent::external::External;
use crate::state::tab::Tab;
use alpheus_common::center_control::{busy::Busy, server::Server, show::Show};
use alpheus_common::launcher_ipc::CenterThen;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, Sender};
use std::time::Instant;

/// What follows the tab of a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Then {
    /// The Diagnostics tab's journal of this preset.
    Preset(Preset),
    /// A tool, run at once in the window.
    Tool(External),
}

impl App {
    /// Switches to `tab` and then opens `then`: a preset belongs to the Diagnostics tab and a tool
    /// to its own, whatever `tab` says.
    pub fn show(&mut self, tab: Tab, then: Option<Then>, now: Instant) {
        match then {
            Some(Then::Preset(p)) => {
                self.go_tab(Tab::Diagnostics, now);
                super::open_preset(self, p);
            }
            Some(Then::Tool(e)) => {
                self.go_tab(e.tab(), now);
                self.external = Some(e);
            }
            None => self.go_tab(tab, now),
        }
    }
}

/// Applies a request. A word that names nothing is ignored, the rest of the request still is.
pub fn apply(app: &mut App, show: &Show, now: Instant) {
    let then = match &show.then {
        Some(CenterThen::Preset(w)) => Preset::from_slug(w).map(Then::Preset),
        Some(CenterThen::Tool(w)) => External::from_slug(w).map(Then::Tool),
        None => None,
    };
    // `settings/notifications`: the page rides on the tab's name.
    let (name, page) =
        show.tab.split_once('/').map_or((show.tab.as_str(), None), |(t, p)| (t, crate::app::center::tabs::settings::listed_page(p)));
    match (Tab::from_slug(name), then) {
        (Some(tab), then) => {
            app.show(tab, then, now);
            if let (Tab::Settings, Some(page)) = (tab, page) {
                app.open_settings_page(page);
            }
        }
        (None, Some(then)) => app.show(app.tab, Some(then), now),
        (None, None) => {}
    }
}

/// Runs the tool named by `--tool` before the first draw. Nothing without one.
pub fn start_tool(front: &mut impl Front, app: &mut App, tool: Option<External>, now: Instant) -> io::Result<()> {
    if let Some(tool) = tool {
        app.show(tool.tab(), Some(Then::Tool(tool)), now);
        front.tools(app)?;
    }
    Ok(())
}

/// The loop of a window: the `--tool` tool first (before anything is drawn), then the turns until
/// one says `Done`.
pub fn run_loop(
    front: &mut impl Front,
    app: &mut App,
    tool: Option<External>,
    stop: &AtomicBool,
    tx: &Sender<Request>,
    rx: &Receiver<Update>,
    displays: &dyn Displays,
) -> io::Result<()> {
    start_tool(front, app, tool, Instant::now())?;
    while super::turn(front, app, stop, tx, rx, displays)? == Flow::Continue {}
    Ok(())
}

/// The window's control socket and the busy lock's place.
pub struct Control {
    server: Server,
    dir: PathBuf,
    token: String,
}

impl Control {
    /// Binds the socket of `token` in `dir`.
    pub fn bind(dir: &Path, token: &str) -> io::Result<Control> {
        Ok(Control { server: Server::bind(dir, token)?, dir: dir.to_path_buf(), token: token.to_string() })
    }

    /// Applies every request waiting on the socket.
    pub fn serve(&self, app: &mut App, now: Instant) {
        let mut shows = Vec::new();
        self.server.serve(&mut shows);
        for s in &shows {
            apply(app, s, now);
        }
    }

    /// Takes the busy lock; none when something already holds it.
    fn hold(&self) -> Option<Busy> {
        Busy::hold(&self.dir, &self.token).ok()
    }
}

/// Runs `f` with the busy lock held, when the window is managed: released the moment `f` returns.
pub fn while_busy<R>(control: Option<&Control>, f: impl FnOnce() -> R) -> R {
    let _busy = control.and_then(Control::hold);
    f()
}
