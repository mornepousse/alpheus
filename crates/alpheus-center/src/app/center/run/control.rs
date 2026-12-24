//! `Control`, the managed window's control socket and its busy flag.

use crate::app::center::App;
use crate::app::center::run::managed::apply;
use alpheus_common::center_control::busy::Busy;
use alpheus_common::center_control::server::Server;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Instant;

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
