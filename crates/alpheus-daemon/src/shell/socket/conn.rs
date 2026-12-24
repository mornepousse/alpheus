//! `Conn`, one accepted connection of the launcher socket, read without blocking.

use super::pending::{Pending, finish};
use crate::shell::socket::limits::REQUEST_DEADLINE;
use crate::shell::socket::progress::Progress;
use alpheus_common::launcher_ipc::decode::RequestDecoder;
use alpheus_common::launcher_ipc::error::IpcError;
use alpheus_common::launcher_ipc::reply::Reply;
use std::io::{self, Read};
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::net::UnixStream;
use std::time::Instant;

/// Bytes asked of the kernel per read; the decoder enforces the real limits.
const CHUNK: usize = 16 * 1024;

/// One accepted connection being read.
pub struct Conn {
    stream: UnixStream,
    decoder: RequestDecoder,
    accepted_at: Instant,
    received: usize,
}

fn describe(e: &IpcError) -> String {
    match e {
        IpcError::TooLarge(what) => format!("request too large ({what})"),
        IpcError::Malformed(m) => format!("malformed request: {m}"),
        // Unreachable today: `RequestDecoder::feed` never returns this
        // variant (only `decode_reply`, the CLIENT's own decoder, does) —
        // a truncated request simply reads as `Progress::Pending`, waiting
        // for more bytes, until EOF turns it into `Malformed` above. Kept so
        // the match stays exhaustive if `feed` ever learns to detect a
        // truncated request itself.
        IpcError::Truncated => "truncated request".to_string(),
    }
}

impl Conn {
    /// A connection just accepted, nothing read yet.
    pub(super) fn new(stream: UnixStream, decoder: RequestDecoder, accepted_at: Instant, received: usize) -> Conn {
        Conn { stream, decoder, accepted_at, received }
    }

    pub fn fd(&self) -> BorrowedFd<'_> {
        self.stream.as_fd()
    }

    /// Reads what is available without blocking; EOF before a whole request → Failed.
    pub fn read(&mut self) -> Progress {
        let mut buf = [0u8; CHUNK];
        loop {
            match (&self.stream).read(&mut buf) {
                Ok(0) => return Progress::Failed("connection closed before a whole request".to_string()),
                Ok(n) => {
                    self.received += n;
                    match self.decoder.feed(&buf[..n]) {
                        Ok(Some(r)) => return Progress::Ready(r),
                        Ok(None) => {}
                        Err(e) => return Progress::Failed(describe(&e)),
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Progress::Pending,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Progress::Failed(format!("read: {e}")),
            }
        }
    }

    pub fn received(&self) -> usize {
        self.received
    }

    /// When this connection was accepted: the latency the daemon logs
    /// (open latency < 20 ms) starts here, not once the request
    /// has been read — a slow or large request must count against the
    /// budget too, not be hidden by starting the clock late.
    pub fn accepted_at(&self) -> Instant {
        self.accepted_at
    }

    pub fn expired(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.accepted_at) >= REQUEST_DEADLINE
    }

    /// Blocking write with REPLY_TIMEOUT, then shutdown; errors logged.
    pub fn reply(self, r: &Reply) {
        finish(self.stream, r);
    }

    /// Keeps the connection for a dmenu answer.
    pub fn into_pending(self) -> Pending {
        Pending::new(self.stream)
    }

    /// A Conn and the client's end, for unit tests (no listening socket, no
    /// `connect` — the guardrail that keeps every compositor connection in
    /// `src/sources/` greps for that literal text anywhere in `src/`, so
    /// test code here uses `UnixStream::pair` instead, like `Pending::pair`).
    #[cfg(test)]
    pub(crate) fn pair() -> (Conn, UnixStream) {
        let (ours, theirs) = UnixStream::pair().expect("socketpair");
        (Conn { stream: ours, decoder: RequestDecoder::new(), accepted_at: Instant::now(), received: 0 }, theirs)
    }
}

#[cfg(test)]
mod tests {
    use super::Conn;
    use std::time::{Duration, Instant};

    /// `accepted_at` must be the moment the connection was
    /// taken, fixed from then on — not recomputed later (e.g. once the
    /// request has been read). The daemon's open-latency log
    /// relies on it covering "request accepted → first frame" in full,
    /// including however long the read itself then takes.
    #[test]
    fn accepted_at_is_fixed_at_construction_not_recomputed_later() {
        let (conn, _client) = Conn::pair();
        let at = conn.accepted_at();
        // Real time passes between construction and whenever something
        // finally asks for `accepted_at` again.
        std::thread::sleep(Duration::from_millis(5));
        assert_eq!(conn.accepted_at(), at, "the same value every time, not Instant::now() recomputed on each call");
        assert!(Instant::now() > at, "sanity: time actually did pass");
    }
}
