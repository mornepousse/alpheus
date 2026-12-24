//! `Pending`, a dmenu client waiting for its answer, and the bounded reply that closes a connection.

use super::limits::REPLY_TIMEOUT;
use alpheus_base::log::write as log;
use alpheus_common::launcher_ipc::encode::encode_reply;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::scrub::zero;
use std::io::{self, Write};
use std::net::Shutdown;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

/// A dmenu client waiting for its answer.
pub struct Pending {
    stream: UnixStream,
}

/// Writes all of `bytes` within `limit` IN ALL (the write timeout is
/// re-armed with what is left before each call), blocking.
fn send_within(stream: &UnixStream, bytes: &[u8], limit: Duration) -> io::Result<()> {
    stream.set_nonblocking(false)?;
    let deadline = Instant::now() + limit;
    let mut rest = bytes;
    while !rest.is_empty() {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "reply timed out"));
        }
        stream.set_write_timeout(Some(left))?;
        match (&*stream).write(rest) {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(n) => rest = &rest[n..],
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// Sends the reply (bounded), then shuts the connection down both ways: the
/// client must see EOF now, not whenever the caller happens to drop its
/// last handle to this fd (see the module doc).
pub(super) fn finish(stream: UnixStream, r: &Reply) {
    let mut bytes = encode_reply(r);
    if let Err(e) = send_within(&stream, &bytes, REPLY_TIMEOUT) {
        log(&format!("launcher socket: reply not delivered: {word}", word = alpheus_base::log::error_word(&e)));
    }
    // A chosen text may be a `--password`: its encoded copy is overwritten before it is freed.
    if matches!(r, Reply::Chosen(_)) {
        zero(&mut bytes);
    }
    let _ = stream.shutdown(Shutdown::Both);
}

impl Pending {
    /// A client kept for its answer.
    pub(super) fn new(stream: UnixStream) -> Pending {
        Pending { stream }
    }

    pub fn fd(&self) -> BorrowedFd<'_> {
        self.stream.as_fd()
    }

    /// True once the client CLOSED its end: POLLHUP (both directions shut),
    /// POLLERR or POLLNVAL. A half-close (`shutdown(SHUT_WR)` after sending,
    /// which only raises POLLRDHUP and makes reads return 0) is NOT a
    /// hang-up: that client still waits for its answer.
    pub fn hung_up(&self) -> bool {
        let mut fds = [libc::pollfd { fd: self.stream.as_raw_fd(), events: 0, revents: 0 }];
        // Timeout 0: never blocks.
        let ready = alpheus_base::sys::calls::poll(&mut fds, 0).is_ok_and(|r| r > 0);
        let [p] = fds;
        ready && p.revents & (libc::POLLHUP | libc::POLLERR | libc::POLLNVAL) != 0
    }

    pub fn reply(self, r: &Reply) {
        finish(self.stream, r);
    }

    /// A Pending and the client's end, for unit tests elsewhere in the crate
    /// (surface.rs): no listening socket, no `connect`.
    #[cfg(test)]
    pub(crate) fn pair() -> (Pending, UnixStream) {
        let (ours, theirs) = UnixStream::pair().expect("socketpair");
        (Pending { stream: ours }, theirs)
    }
}

#[cfg(test)]
mod tests {
    use super::Pending;
    use alpheus_common::launcher_ipc::reply::Reply;
    use std::io::Read;
    use std::time::Duration;

    #[test]
    fn pair_gives_a_pending_whose_peer_reads_the_reply() {
        let (pending, mut peer) = Pending::pair();
        pending.reply(&Reply::Cancelled);
        let mut bytes = Vec::new();
        peer.read_to_end(&mut bytes).unwrap();
        assert_eq!(alpheus_common::launcher_ipc::decode::decode_reply(&bytes).unwrap(), Reply::Cancelled);
    }

    /// The contract callers rely on: a reply closes the
    /// connection right there, not whenever the last handle to the fd
    /// happens to drop. Proven with a genuinely independent duplicate of
    /// the server's fd kept alive past the call: with `close()`/`Drop`
    /// alone (no reference count at zero), the peer would never see EOF
    /// and this read would time out instead of completing.
    #[test]
    fn a_reply_closes_the_connection_even_if_another_handle_to_the_fd_is_still_open() {
        let (pending, mut peer) = Pending::pair();
        let _dup = pending.stream.try_clone().expect("dup the server's fd");
        pending.reply(&Reply::Done);
        peer.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let mut bytes = Vec::new();
        peer.read_to_end(&mut bytes).expect("the client must see EOF (and so the full reply) despite the open duplicate");
        assert_eq!(alpheus_common::launcher_ipc::decode::decode_reply(&bytes).unwrap(), Reply::Done);
    }
}
