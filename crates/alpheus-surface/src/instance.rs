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

use alpheus_center::app::action::Tab;
use alpheus_center::app::run::Options;
use alpheus_center::diagnostics::query::Preset;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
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
pub fn request_for(options: &Options, tab_given: bool) -> Request {
    if tab_given { Request::Show { tab: options.tab, preset: options.preset } } else { Request::Toggle }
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
    let line = line.strip_suffix('\n').unwrap_or(line);
    // Only single spaces separate the words; any other white space is not a request.
    if line.chars().any(|c| c.is_whitespace() && c != ' ') {
        return None;
    }
    let mut words = line.split(' ');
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

/// The surface that owns the lock and the socket; dropping it frees both. Drop it first when
/// closing: the socket goes before the lock, and a request written to it after the last read is lost.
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

/// The longest a connection is waited on for its line: an honest start writes it the moment it
/// connects, a silent one is dropped.
const READ_WAIT: Duration = Duration::from_millis(5);
/// Accepting stops after this long in one call (a flood of silent connections); the listener is
/// still readable, so the loop comes back.
const SERVE_BUDGET: Duration = Duration::from_millis(50);

/// Whether the peer of `s` runs as user `uid` (SO_PEERCRED).
fn peer_is(s: &UnixStream, uid: u32) -> bool {
    let mut cred = libc::ucred { pid: 0, uid: 0, gid: 0 };
    let mut len = size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: getsockopt(2) on a descriptor `s` owns, into a `ucred` of the length given.
    let r = unsafe { libc::getsockopt(s.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, (&raw mut cred).cast(), &mut len) };
    r == 0 && cred.uid == uid
}

/// The line one connection sends: at most `MAX_LINE` bytes with its newline (`decode` refuses
/// longer), from our own user, all of it within `READ_WAIT`. None for anything else.
fn read_line(mut s: UnixStream, uid: u32) -> Option<String> {
    use std::io::Read;
    if !peer_is(&s, uid) {
        return None;
    }
    let deadline = Instant::now() + READ_WAIT;
    let mut buf = [0u8; MAX_LINE + 1];
    let mut n = 0;
    while n < buf.len() && !buf[..n].contains(&b'\n') {
        // The whole line shares the delay: a writer dripping bytes does not stretch it.
        let left = deadline.checked_duration_since(Instant::now()).filter(|d| !d.is_zero())?;
        s.set_read_timeout(Some(left)).ok()?;
        match s.read(&mut buf[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(_) => return None,
        }
    }
    String::from_utf8(buf[..n].to_vec()).ok()
}

/// Accepts every connection waiting on `listener` (until none is left, or `SERVE_BUDGET` passed),
/// reads the one line each carries and pushes the requests that decode onto `out`. A backlog
/// is never left to fill: a start would then block on its connect.
pub fn serve(listener: &UnixListener, out: &mut Vec<Request>) {
    // SAFETY: geteuid(2) takes nothing.
    let uid = unsafe { libc::geteuid() };
    let start = Instant::now();
    while start.elapsed() < SERVE_BUDGET {
        let Ok((s, _)) = listener.accept() else { return };
        if let Some(r) = read_line(s, uid).and_then(|l| decode(&l)) {
            out.push(r);
        }
    }
}

/// Who this start is.
pub enum Claim {
    /// Nobody was there: this start owns the surface.
    First(Owner),
    /// The request was handed to the surface that was there.
    Sent,
}

/// Owns the surface in `dir` (created, and kept, 0700), or sends `r` to its owner. The start
/// tries the lock, then the owner's socket, again and again for `RETRY_FOR`: an owner that is
/// starting has the lock before its socket, one that is closing drops the socket before the lock.
/// Neither within the delay is an error (`TimedOut`): nothing is opened.
pub fn claim(dir: &Path, r: &Request) -> io::Result<Claim> {
    DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    // A directory made earlier, with another mode, is tightened.
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    let lock = OpenOptions::new().create(true).truncate(false).write(true).mode(0o600).open(dir.join(LOCK))?;
    let socket = dir.join(SOCKET);
    let start = Instant::now();
    loop {
        // SAFETY: flock(2) on a descriptor this function owns.
        if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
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
        // A blocking connect: std has no timeout for Unix sockets, so a frozen owner whose backlog
        // is full can hold this start here (a start is a short-lived process, never the surface).
        if let Ok(mut s) = UnixStream::connect(&socket) {
            s.write_all(encode(r).as_bytes())?;
            return Ok(Claim::Sent);
        }
        if start.elapsed() >= RETRY_FOR {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "no answer"));
        }
        sleep(RETRY_EVERY);
    }
}

#[cfg(test)]
mod tests;
