//! The control channel of the managed control-center window: per window, a socket the managed
//! `alpheus` serves (the daemon sends it a tab or tool switch) and a lock file it holds while a
//! child tool runs (the daemon asks whether the window is busy). Both are named by a token the
//! daemon picks before it spawns the window.
//!
//! Never:
//! - wait: `send` is a nonblocking connect and write, a full backlog or no listener is `false`;
//! - trust a peer of another user, or wait on a silent one past `READ_WAIT`;
//! - build a path from a token that fails `token_ok`;
//! - log or send anything but the request's fixed words.
//!
//! Short-lived duplicate of the serving half of `alpheus-surface`'s `instance.rs`, which goes with
//! that crate.
//!
//! See: docs/superpowers/specs/2026-12-01-menus-unify-design.md ("Calls left to the builder").

use crate::launcher_ipc::{CenterThen, center_word_ok};
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Read};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// A request is a short line: anything longer is refused.
const MAX_LINE: usize = 64;
/// The longest a connection is waited on for its line: an honest sender writes it the moment it
/// connects, a silent one is dropped.
const READ_WAIT: Duration = Duration::from_millis(5);
/// Accepting stops after this long in one call (a flood of silent connections); the listener is
/// still readable, so the loop comes back.
const SERVE_BUDGET: Duration = Duration::from_millis(50);

/// The directory of the sockets and locks: `$XDG_RUNTIME_DIR/alpheus`.
pub fn dir() -> PathBuf {
    crate::paths::runtime_dir().join("alpheus")
}

/// The socket of the window named `token`.
pub fn socket_path(dir: &Path, token: &str) -> PathBuf {
    dir.join(format!("center-{token}.sock"))
}

/// The busy lock of the window named `token`.
pub fn busy_path(dir: &Path, token: &str) -> PathBuf {
    dir.join(format!("center-{token}.busy"))
}

/// A token is digits, one `-`, digits: at most 24 bytes. Anything else names no path.
pub fn token_ok(t: &str) -> bool {
    let Some((a, b)) = t.split_once('-') else { return false };
    t.len() <= 24 && [a, b].iter().all(|p| !p.is_empty() && p.bytes().all(|c| c.is_ascii_digit()))
}

/// What the daemon asks the managed `alpheus`: show this tab, and then a preset or a tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Show {
    pub tab: String,
    pub then: Option<CenterThen>,
}

/// The wire form: `show <tab>[ preset=<p>| tool=<t>]\n`.
pub fn encode(s: &Show) -> String {
    match &s.then {
        None => format!("show {}\n", s.tab),
        Some(CenterThen::Preset(p)) => format!("show {} preset={p}\n", s.tab),
        Some(CenterThen::Tool(t)) => format!("show {} tool={t}\n", s.tab),
    }
}

/// The request a line says, or `None` for a long, empty or unknown one. Words are checked for
/// shape only (`center_word_ok`); the meaning is the receiver's.
pub fn decode(line: &str) -> Option<Show> {
    if line.len() > MAX_LINE {
        return None;
    }
    let line = line.strip_suffix('\n').unwrap_or(line);
    let mut words = line.split(' ');
    if words.next()? != "show" {
        return None;
    }
    let tab = words.next().filter(|t| center_word_ok(t))?;
    let then = match words.next() {
        None => None,
        Some(w) => match (w.strip_prefix("preset="), w.strip_prefix("tool=")) {
            (Some(v), _) if center_word_ok(v) => Some(CenterThen::Preset(v.into())),
            (_, Some(v)) if center_word_ok(v) => Some(CenterThen::Tool(v.into())),
            _ => return None,
        },
    };
    words.next().is_none().then(|| Show { tab: tab.into(), then })
}

/// Creates `dir` if need be and keeps it 0700: the sockets and locks are the owner's alone.
fn private_dir(dir: &Path) -> io::Result<()> {
    DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
}

fn bad_token() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "bad token")
}

/// Whether the peer of `s` runs as user `uid` (SO_PEERCRED).
fn peer_is(s: &UnixStream, uid: u32) -> bool {
    let mut cred = libc::ucred { pid: 0, uid: 0, gid: 0 };
    let mut len = size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: getsockopt(2) on a descriptor `s` owns, into a `ucred` of the length given.
    let r = unsafe { libc::getsockopt(s.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, (&raw mut cred).cast(), &mut len) };
    r == 0 && cred.uid == uid
}

/// The line one connection sends: at most `MAX_LINE` bytes with its newline, from our own user,
/// all of it within `READ_WAIT`. None for anything else.
fn read_line(mut s: UnixStream, uid: u32) -> Option<String> {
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

/// The socket a managed `alpheus` serves; dropping it removes the file, if it is still ours.
pub struct Server {
    listener: UnixListener,
    socket: PathBuf,
    /// (device, inode) of the file this server bound: a later window of the same token replaces
    /// the file, and this one's drop must not remove that one.
    id: (u64, u64),
}

impl Server {
    /// Binds the socket of `token` in `dir` (created, and kept, 0700). A file already there is a
    /// crashed window's (a token is `<pid>-<counter>`, which a restarted daemon can repeat): it is
    /// replaced, and its owner's drop leaves the new file alone (`Server::id`).
    pub fn bind(dir: &Path, token: &str) -> io::Result<Server> {
        if !token_ok(token) {
            return Err(bad_token());
        }
        private_dir(dir)?;
        let socket = socket_path(dir, token);
        match fs::remove_file(&socket) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        let listener = UnixListener::bind(&socket)?;
        listener.set_nonblocking(true)?;
        let id = file_id(&socket)?;
        Ok(Server { listener, socket, id })
    }

    /// The listener, nonblocking, for the event loop to watch.
    pub fn listener(&self) -> &UnixListener {
        &self.listener
    }

    /// Accepts every connection waiting (until none is left, or `SERVE_BUDGET` passed), reads the
    /// one line each carries and pushes the requests that decode onto `out`. A backlog is never
    /// left to fill.
    pub fn serve(&self, out: &mut Vec<Show>) {
        let mut lines = Vec::new();
        self.lines(&mut lines);
        out.extend(lines.iter().filter_map(|l| decode(l)));
    }

    /// The raw lines `serve` decodes.
    fn lines(&self, out: &mut Vec<String>) {
        // SAFETY: geteuid(2) takes nothing.
        let uid = unsafe { libc::geteuid() };
        let start = Instant::now();
        while start.elapsed() < SERVE_BUDGET {
            let Ok((s, _)) = self.listener.accept() else { return };
            out.extend(read_line(s, uid));
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        if file_id(&self.socket).is_ok_and(|id| id == self.id) {
            let _ = fs::remove_file(&self.socket);
        }
    }
}

/// (device, inode) of the file at `path`, symlinks not followed.
fn file_id(path: &Path) -> io::Result<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    fs::symlink_metadata(path).map(|m| (m.dev(), m.ino()))
}

/// The lock held while a child tool runs: dropping it (or the process ending) frees it.
pub struct Busy {
    _file: File,
}

impl Busy {
    /// Takes `flock(LOCK_EX)` on the busy file of `token` in `dir`, creating it. Fails when
    /// something already holds it.
    pub fn hold(dir: &Path, token: &str) -> io::Result<Busy> {
        if !token_ok(token) {
            return Err(bad_token());
        }
        private_dir(dir)?;
        let file = OpenOptions::new().create(true).truncate(false).write(true).mode(0o600).open(busy_path(dir, token))?;
        // SAFETY: flock(2) on a descriptor `file` owns.
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Busy { _file: file })
    }
}

/// Whether the window of `token` holds its busy lock: one open and one nonblocking shared lock,
/// released at once. No file, or a bad token, is not busy.
pub fn is_busy(dir: &Path, token: &str) -> bool {
    if !token_ok(token) {
        return false;
    }
    let Ok(file) = File::open(busy_path(dir, token)) else { return false };
    // SAFETY: flock(2) on a descriptor `file` owns; closing it drops the lock.
    let r = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_SH | libc::LOCK_NB) };
    r != 0 && io::Error::last_os_error().kind() == io::ErrorKind::WouldBlock
}

/// Sends `s` to the window of `token`, never waiting: false when nobody listens, the backlog is
/// full or the write is short.
pub fn send(dir: &Path, token: &str, s: &Show) -> bool {
    send_line(dir, token, &encode(s))
}

/// Writes `line` to the socket of `token`, never waiting: a nonblocking connect (a full backlog
/// is `EAGAIN`) and one write. False when nobody listens, the backlog is full or the write is short.
fn send_line(dir: &Path, token: &str, line: &str) -> bool {
    use std::os::unix::ffi::OsStrExt;
    if !token_ok(token) {
        return false;
    }
    let path = socket_path(dir, token);
    let bytes = path.as_os_str().as_bytes();
    // SAFETY: an all-zero `sockaddr_un` is valid; the path is copied within its bounds below.
    let mut addr: libc::sockaddr_un = unsafe { std::mem::zeroed() };
    if bytes.len() >= addr.sun_path.len() {
        return false;
    }
    addr.sun_family = libc::AF_UNIX as libc::sa_family_t;
    for (d, s) in addr.sun_path.iter_mut().zip(bytes) {
        *d = *s as libc::c_char;
    }
    // SAFETY: socket(2) takes no pointer; the descriptor it returns is wrapped at once.
    let fd = unsafe { libc::socket(libc::AF_UNIX, libc::SOCK_STREAM | libc::SOCK_NONBLOCK | libc::SOCK_CLOEXEC, 0) };
    if fd < 0 {
        return false;
    }
    // SAFETY: `fd` is a fresh descriptor nothing else owns.
    let fd = unsafe { OwnedFd::from_raw_fd(fd) };
    // SAFETY: connect(2) with a `sockaddr_un` of the size given.
    let r = unsafe { libc::connect(fd.as_raw_fd(), (&raw const addr).cast(), size_of::<libc::sockaddr_un>() as libc::socklen_t) };
    if r != 0 {
        return false;
    }
    // SAFETY: write(2) of `line`'s bytes on a descriptor `fd` owns.
    let n = unsafe { libc::write(fd.as_raw_fd(), line.as_ptr().cast(), line.len()) };
    usize::try_from(n) == Ok(line.len())
}

#[cfg(test)]
mod tests;
