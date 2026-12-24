//! The client's side of the socket: one request, one reply, under a deadline.

use super::decode::decode_reply;
use super::encode::encode_request;
use super::limits::{MAX_DMENU_BYTES, MAX_HEADER};
use super::reply::Reply;
use super::request::Request;
use super::scrub::zero;
use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::{Duration, Instant};

/// Connects, sends `request`, waits for the reply: one total deadline of `timeout`. A missing
/// socket or a refused connection keeps its kind (`NotFound`, `ConnectionRefused`: the daemon is
/// not running), a silent daemon is `TimedOut`, anything unreadable `InvalidData`; the message of
/// each is the one the client prints.
pub fn exchange(socket: &Path, request: &Request, timeout: Duration) -> io::Result<Reply> {
    exchange_waiting(socket, request, Some(timeout))
}

/// `exchange` with the wait chosen by the caller: None waits for the person, as long as it takes
/// (`Request::reply_timeout`: dmenu). The write side is never shut down after sending: the daemon
/// reads a hang-up as "the client went away" and would close a waiting dmenu. The total deadline is
/// not a per-read allowance that a daemon trickling one byte at a time could restart forever.
pub fn exchange_waiting(socket: &Path, request: &Request, timeout: Option<Duration>) -> io::Result<Reply> {
    let mut stream = UnixStream::connect(socket).map_err(|e| match e.kind() {
        kind @ (ErrorKind::NotFound | ErrorKind::ConnectionRefused) => {
            io::Error::new(kind, format!("alpheus-demon is not running (no launcher socket at {})", socket.display()))
        }
        kind => io::Error::new(kind, format!("cannot reach the launcher socket {}: {e}", socket.display())),
    })?;
    stream.set_write_timeout(timeout).map_err(|e| io::Error::new(e.kind(), format!("socket setup failed: {e}")))?;
    let deadline = timeout.map(|t| Instant::now() + t);
    let sent = stream.write_all(&encode_request(request));
    let mut answer = Vec::new();
    let read = read_reply(&mut stream, &mut answer, deadline);
    let reply = answer_of(sent, read, &answer, timeout);
    // The reply's bytes held the typed password: overwritten before they are freed.
    if matches!(request, Request::Dmenu { flags, .. } if flags.password) {
        zero(&mut answer);
    }
    reply
}

/// The reply in `answer`, or why there is none.
fn answer_of(sent: io::Result<()>, read: io::Result<()>, answer: &[u8], timeout: Option<Duration>) -> io::Result<Reply> {
    // A daemon that refuses early (request too large) answers before we finished sending.
    if let Ok(reply) = decode_reply(answer) {
        return Ok(reply);
    }
    if let Err(e) = sent {
        return Err(io::Error::new(e.kind(), format!("cannot send the request: {e}")));
    }
    match read {
        Err(e) if e.kind() == ErrorKind::TimedOut => {
            let secs = timeout.map_or(0, |t| t.as_secs());
            Err(io::Error::new(ErrorKind::TimedOut, format!("no answer from alpheus-demon within {secs} s")))
        }
        Err(e) => Err(io::Error::new(e.kind(), format!("cannot read the answer: {e}"))),
        Ok(()) => {
            decode_reply(answer).map_err(|e| io::Error::new(ErrorKind::InvalidData, format!("unexpected answer from alpheus-demon: {e}")))
        }
    }
}

/// Reads the reply into `answer`, bounded to `MAX_HEADER + MAX_DMENU_BYTES + 1` bytes (enough to
/// tell an oversized or malformed answer apart without ever reading an unbounded stream). With a
/// `deadline`, the whole loop is given up on as a single total budget: the remaining time is
/// recomputed before every read.
fn read_reply(stream: &mut UnixStream, answer: &mut Vec<u8>, deadline: Option<Instant>) -> io::Result<()> {
    const BOUND: usize = MAX_HEADER + MAX_DMENU_BYTES + 1;
    let mut chunk = [0u8; 64 * 1024];
    loop {
        if answer.len() >= BOUND {
            return Ok(());
        }
        if let Some(dl) = deadline {
            let remaining = dl.checked_duration_since(Instant::now()).filter(|d| !d.is_zero());
            let Some(remaining) = remaining else {
                return Err(io::Error::new(ErrorKind::TimedOut, "deadline exceeded"));
            };
            stream.set_read_timeout(Some(remaining))?;
        }
        let want = chunk.len().min(BOUND - answer.len());
        match stream.read(&mut chunk[..want]) {
            Ok(0) => return Ok(()),
            Ok(n) => answer.extend_from_slice(&chunk[..n]),
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                return Err(io::Error::new(ErrorKind::TimedOut, "deadline exceeded"));
            }
            Err(e) => return Err(e),
        }
    }
}
