//! `Server`, the launcher's listening socket: bound owner-only, its peers checked by uid.

use super::Conn;
use alpheus_base::log::write as log;
use alpheus_common::launcher_ipc::request::RequestDecoder;
use std::io;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Listening socket; Drop unlinks the file.
pub struct Server {
    listener: UnixListener,
    path: PathBuf,
}

/// The socket is the user's: only their own processes may talk to it (not
/// even root, which has other ways in anyway).
pub fn peer_allowed(peer_uid: u32, our_uid: u32) -> bool {
    peer_uid == our_uid
}

fn peer_uid(stream: &UnixStream) -> io::Result<u32> {
    let mut cred = libc::ucred { pid: 0, uid: 0, gid: 0 };
    let mut len = size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: getsockopt(2) writes at most `len` bytes into `cred`, a valid
    // `ucred` owned by this frame; the fd is open for the whole call.
    let r = unsafe {
        libc::getsockopt(stream.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, (&mut cred as *mut libc::ucred).cast(), &mut len)
    };
    if r != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(cred.uid)
}

impl Server {
    /// Removes a stale file (the instance lock guarantees no other daemon),
    /// binds, chmod 0600, non-blocking.
    ///
    /// Between the bind call below and the `set_permissions` call right
    /// after it, the socket briefly exists with whatever mode the umask
    /// gives it, not yet 0600. The first barrier against that window is not
    /// this chmod at all: it is `$XDG_RUNTIME_DIR` itself, always created
    /// 0700 by the session (systemd-logind or equivalent) — no other user
    /// can even look up the path to reach the socket file during the
    /// window, whatever its own mode says. The chmod below narrows it
    /// further, for the owner's other processes and defense in depth, but
    /// the directory is what makes the window harmless rather than merely
    /// short.
    pub fn bind(path: &Path) -> io::Result<Server> {
        match std::fs::remove_file(path) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        let listener = UnixListener::bind(path)?;
        // Built before the chmod: if it fails, Drop still unlinks the file.
        let server = Server { listener, path: path.to_path_buf() };
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
        server.listener.set_nonblocking(true)?;
        Ok(server)
    }

    pub fn fd(&self) -> BorrowedFd<'_> {
        self.listener.as_fd()
    }

    /// Ok(None): nothing taken this time (EAGAIN, refused peer, aborted
    /// client); the caller must stay level-triggered.
    pub fn accept(&self) -> io::Result<Option<Conn>> {
        // SAFETY: getuid(2) cannot fail.
        self.accept_with(peer_uid, unsafe { libc::getuid() })
    }

    /// `accept` with the peer's uid lookup and our own uid injected: lets a
    /// test exercise the refusal path with a fake, mismatched peer, without
    /// a second real uid to connect from (`peer_uid` itself calls
    /// `getsockopt(SO_PEERCRED)`, unfakeable from inside a test).
    pub fn accept_with(&self, peer_uid_fn: impl Fn(&UnixStream) -> io::Result<u32>, our_uid: u32) -> io::Result<Option<Conn>> {
        let stream = match self.listener.accept() {
            Ok((s, _)) => s,
            // ECONNABORTED: that one client gave up before the accept; the
            // listener is fine (the next pass takes the others).
            Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted | io::ErrorKind::ConnectionAborted) => {
                return Ok(None);
            }
            // Anything else (EMFILE, ENFILE, ENOBUFS…) stays pending: the
            // caller pauses the listener (glue/mod.rs, `drain_listener`).
            Err(e) => return Err(e),
        };
        match peer_uid_fn(&stream) {
            Ok(uid) if peer_allowed(uid, our_uid) => {}
            Ok(uid) => {
                log(&format!("launcher socket: peer uid {uid} refused"));
                return Ok(None);
            }
            Err(e) => {
                log(&format!("launcher socket: peer credentials unreadable: {word}", word = alpheus_base::log::error_word(&e)));
                return Ok(None);
            }
        }
        // accept4(2) does not pass O_NONBLOCK on to the new socket.
        stream.set_nonblocking(true)?;
        Ok(Some(Conn { stream, decoder: RequestDecoder::new(), accepted_at: Instant::now(), received: 0 }))
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::peer_allowed;

    #[test]
    fn only_the_same_uid_is_allowed() {
        assert!(peer_allowed(1000, 1000));
        assert!(!peer_allowed(0, 1000), "not even root: the socket is the user's");
        assert!(!peer_allowed(1001, 1000));
    }
}
