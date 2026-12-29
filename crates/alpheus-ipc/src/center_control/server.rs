//! `Server`, the socket a managed window serves: one short line per connection, from our own user.

use super::show::{MAX_LINE, Show, decode};
use super::token::{bad_token, private_dir, socket_path, token_ok};
use alpheus_common::paths::euid;
use std::fs;
use std::io::{self, Read};
use std::os::fd::AsRawFd;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The longest a connection is waited on for its line: an honest sender writes it the moment it
/// connects, a silent one is dropped.
const READ_WAIT: Duration = Duration::from_millis(5);
/// Accepting stops after this long in one call (a flood of silent connections); the listener is
/// still readable, so the loop comes back.
const SERVE_BUDGET: Duration = Duration::from_millis(50);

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
    pub(super) fn lines(&self, out: &mut Vec<String>) {
        let uid = euid();
        let start = Instant::now();
        while start.elapsed() < SERVE_BUDGET {
            let Ok((s, _)) = self.listener.accept() else { return };
            out.extend(read_line(s, uid, READ_WAIT));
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

/// The credentials of the program at the other end of the Unix socket `s` (SO_PEERCRED).
pub fn peer_cred(s: &impl AsRawFd) -> io::Result<libc::ucred> {
    let mut cred = libc::ucred { pid: 0, uid: 0, gid: 0 };
    let mut len = size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: getsockopt(2) on a descriptor `s` owns, into a `ucred` of the length given.
    let r = unsafe { libc::getsockopt(s.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, (&raw mut cred).cast(), &mut len) };
    if r != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(cred)
}

/// Whether the peer of `s` runs as user `uid`.
pub(super) fn peer_is(s: &UnixStream, uid: u32) -> bool {
    peer_cred(s).is_ok_and(|c| c.uid == uid)
}

/// The line one connection sends: at most `MAX_LINE` bytes with its newline, from our own user,
/// all of it within `wait`. None for anything else.
fn read_line(mut s: UnixStream, uid: u32, wait: Duration) -> Option<String> {
    if !peer_is(&s, uid) {
        return None;
    }
    let deadline = Instant::now() + wait;
    let mut buf = [0u8; MAX_LINE + 1];
    let mut n = 0;
    while n < buf.len() && !buf[..n].contains(&b'\n') {
        // The whole line shares the delay: a writer dripping bytes does not stretch it.
        let left = deadline.checked_duration_since(Instant::now()).filter(|d| !d.is_zero())?;
        s.set_read_timeout(Some(left)).ok()?;
        match s.read(&mut buf[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            // A signal cut the read short: again, under what is left of the delay.
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
    String::from_utf8(buf[..n].to_vec()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launcher_ipc::client::tests::interrupting;
    use std::io::Write;

    #[test]
    fn a_line_read_a_signal_interrupted_is_retried() {
        let (reader, mut writer) = UnixStream::pair().unwrap();
        let uid = euid();
        let line = interrupting(
            move |interrupt| {
                interrupt();
                // A reader that gave up has hung up: its own result says why.
                let _ = writer.write_all(b"home\n");
            },
            || read_line(reader, uid, Duration::from_secs(5)),
        );
        assert_eq!(line.as_deref(), Some("home\n"));
    }
}
