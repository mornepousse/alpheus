//! Compositor event sources: READ-ONLY connection, publishing of the
//! normalized state, backoff with growing delay when the source goes down
//! (1 s, 2 s, 4 s… 30 s at most; back to 1 s after a success). While down,
//! the bar shows "–". The compositor is detected once at start (`detect`), in the usual session-script
//! order, with niri last.
//!
//! Never:
//! - write to a compositor: each backend's requests are a fixed list, checked by
//!   `compositor_requests_are_read_only`, `mango_writes_only_its_request_lines` and
//!   `sway_writes_only_its_messages`; the one write alpheus makes is the configured
//!   workspace command, from `actions.rs`;
//! - open a socket anywhere else (`compositor_sockets_opened_only_in_sources`);
//! - poll: every backend blocks on its socket, so a quiet session costs no wake-up.
//!
//! See: docs/compositors.md (what each compositor gives and what `alpheus-wm` stands for),
//! docs/features/bar.md ("What the bar reads, and what it writes"), docs/ARCHITECTURE.md
//! ("Sources: what feeds the loop").

pub use alpheus_compositor::hypr;
pub use alpheus_compositor::mango;
pub use alpheus_compositor::niri;
pub use alpheus_compositor::peer;
pub use alpheus_compositor::sway;
pub use alpheus_sources::resources;
pub use alpheus_sources::sound;
use alpheus_sources::supervise;
pub use alpheus_sources_dbus::dbus;

use alpheus_base::log::write as log;
use alpheus_compositor::compositor::CompositorState;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
// The tests of this folder reach these through `super::*`.
#[cfg(test)]
use std::io;
#[cfg(test)]
use std::marker::PhantomData;
#[cfg(test)]
use std::time::{Duration, Instant};

pub use alpheus_common::compositor::{Compositor, VARIABLES, detect, mango_socket};
pub use supervise::{Backoff, MAX_DELAY, STABLE_DURATION, spawn_source, supervise};
#[cfg(test)]
pub(crate) use supervise::{SourceGuard, prefixed};

/// The socket a Mango session opens: `$MANGO_INSTANCE_SIGNATURE` read again (the path
/// embeds Mango's pid), or the detected path if the variable is gone or unusable.
fn mango_path(var: impl Fn(&str) -> Option<OsString>, detected: &Path) -> PathBuf {
    mango_socket(var).unwrap_or_else(|| detected.to_path_buf())
}

/// The start line: the backend and its variable, or the four variables when none is set. Never
/// the path (it holds a pid, and nothing in the log needs it).
pub fn describe(c: Option<&Compositor>) -> String {
    match c {
        Some(c) => {
            let (name, variable) = c.name();
            format!("compositor: {name} (${variable})")
        }
        None => format!("no compositor detected ({} unset or empty): the bar shows \"–\"", VARIABLES.join(", ")),
    }
}

/// Starts the compositor source, after one line naming it. No compositor recognized: "–" once,
/// with no backoff (nothing will change in this session). `keyboard`: the states carry the
/// keyboard layout and mode (Mango and Sway; Hyprland and niri never do).
pub fn start(c: Option<Compositor>, keyboard: bool, send: impl Fn(Option<CompositorState>) -> bool + Send + 'static) {
    log(&describe(c.as_ref()));
    let r = match c {
        None => {
            send(None);
            return;
        }
        Some(Compositor::Hyprland { directory }) => spawn_source("compositor", move |p| hypr::session(&directory, p), send),
        Some(Compositor::Niri { socket }) => spawn_source("compositor", move |p| niri::session(&socket, p), send),
        Some(Compositor::Mango { socket }) => {
            spawn_source("compositor", move |p| mango::session(&mango_path(|k| std::env::var_os(k), &socket), keyboard, p), send)
        }
        Some(Compositor::Sway { socket }) => spawn_source("compositor", move |p| sway::session(&socket, keyboard, p), send),
    };
    if let Err(e) = r {
        log(&format!("compositor thread: {word}", word = alpheus_base::log::error_word(&e)));
    }
}

#[cfg(test)]
mod tests;
