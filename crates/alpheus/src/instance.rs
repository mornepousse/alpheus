//! One control center surface at a time: the first `alpheus` started without a terminal owns a
//! lock and a socket in the runtime directory; a second one sends its request there (toggle, or
//! show a tab) and exits.
//!
//! Never:
//! - take part in the terminal version: it opens as many windows as it is run;
//! - trust a socket file alone: a crashed instance leaves one, only the lock says who is alive;
//! - wait more than `RETRY_FOR` for an owner that is still starting;
//! - log or send anything but the request's fixed words.
//!
//! See: docs/superpowers/specs/2026-11-28-control-center-surface-design.md.

use crate::mode::Cli;
use alpheus_center::app::action::Tab;
use alpheus_center::diagnostics::query::Preset;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

/// The lock held for the life of the surface.
const LOCK: &str = "control-center.lock";
/// The socket the lock holder listens on.
const SOCKET: &str = "control-center.sock";
/// A request is a short line: anything longer is refused.
const MAX_LINE: usize = 64;
/// How long a second start waits for an owner that holds the lock but has not bound yet.
const RETRY_FOR: Duration = Duration::from_millis(500);
const RETRY_EVERY: Duration = Duration::from_millis(20);

/// The directory of the lock and the socket: `$XDG_RUNTIME_DIR/alpheus`.
pub fn dir() -> PathBuf {
    alpheus_common::paths::runtime_dir().join("alpheus")
}

/// What a second start asks of the surface that is already there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    Toggle,
    Show { tab: Tab, preset: Option<Preset> },
}

/// `--tab` given asks for that tab; a bare `alpheus` toggles.
pub fn request_for(cli: &Cli, tab_given: bool) -> Request {
    if tab_given { Request::Show { tab: cli.options.tab, preset: cli.options.preset } } else { Request::Toggle }
}

/// The wire form: `toggle\n` or `show <tab>[ <preset>]\n`.
pub fn encode(r: &Request) -> String {
    match r {
        Request::Toggle => "toggle\n".to_string(),
        Request::Show { tab, preset: None } => format!("show {}\n", tab.slug()),
        Request::Show { tab, preset: Some(p) } => format!("show {} {}\n", tab.slug(), p.slug()),
    }
}

/// The request a line says, or `None` for a long, empty or unknown one.
pub fn decode(line: &str) -> Option<Request> {
    if line.len() > MAX_LINE {
        return None;
    }
    let mut words = line.strip_suffix('\n').unwrap_or(line).split(' ');
    let request = match words.next()? {
        "toggle" => Request::Toggle,
        "show" => Request::Show {
            tab: Tab::from_slug(words.next()?)?,
            preset: match words.next() {
                Some(p) => Some(Preset::from_slug(p)?),
                None => None,
            },
        },
        _ => return None,
    };
    words.next().is_none().then_some(request)
}

/// What the surface does with a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Close,
    Show,
    Switch(Tab, Option<Preset>),
}

/// A toggle closes a shown box and shows a hidden one; a show request switches tab (and shows).
pub fn answer(r: Request, hidden: bool) -> Answer {
    match r {
        Request::Toggle if hidden => Answer::Show,
        Request::Toggle => Answer::Close,
        Request::Show { tab, preset } => Answer::Switch(tab, preset),
    }
}

/// The surface that owns the lock and the socket; dropping it frees both.
pub struct Owner {
    listener: UnixListener,
    socket: PathBuf,
    /// Held for its flock: the kernel drops it with the process.
    _lock: File,
}

impl Owner {
    /// The socket the second starts write to (nonblocking).
    pub fn listener(&self) -> &UnixListener {
        &self.listener
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.socket);
    }
}

/// Who this start is.
pub enum Claim {
    /// Nobody was there: this start owns the surface.
    First(Owner),
    /// The request was handed to the surface that was there.
    Sent,
}

/// Owns the surface in `dir` (created 0700), or sends `r` to its owner. An owner that holds the
/// lock but does not answer within `RETRY_FOR` is an error (`TimedOut`): nothing is opened.
pub fn claim(dir: &Path, r: &Request) -> io::Result<Claim> {
    DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    let lock = OpenOptions::new().create(true).truncate(false).write(true).mode(0o600).open(dir.join(LOCK))?;
    // SAFETY: flock(2) on a descriptor this function owns.
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
        let socket = dir.join(SOCKET);
        // Holding the lock, a file here is a crashed instance's.
        match fs::remove_file(&socket) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        let listener = UnixListener::bind(&socket)?;
        listener.set_nonblocking(true)?;
        return Ok(Claim::First(Owner { listener, socket, _lock: lock }));
    }
    let busy = io::Error::last_os_error();
    if busy.kind() != io::ErrorKind::WouldBlock {
        return Err(busy);
    }
    send(&dir.join(SOCKET), r)?;
    Ok(Claim::Sent)
}

/// Writes `r` to the owner, retrying while it is still binding its socket.
fn send(socket: &Path, r: &Request) -> io::Result<()> {
    let start = Instant::now();
    loop {
        match UnixStream::connect(socket) {
            Ok(mut s) => return s.write_all(encode(r).as_bytes()),
            Err(_) if start.elapsed() < RETRY_FOR => sleep(RETRY_EVERY),
            Err(_) => return Err(io::Error::new(io::ErrorKind::TimedOut, "no answer")),
        }
    }
}

#[cfg(test)]
mod tests;
