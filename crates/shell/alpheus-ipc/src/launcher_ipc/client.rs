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
            // A signal cut the read short: again, under what is left of the deadline.
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                return Err(io::Error::new(ErrorKind::TimedOut, "deadline exceeded"));
            }
            Err(e) => return Err(e),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::launcher_ipc::encode::encode_reply;
    use alpheus_common::temp_path::TempPath;
    use std::os::unix::net::UnixListener;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;

    static HANDLED: AtomicUsize = AtomicUsize::new(0);
    /// The handler is the whole process's: one test at a time installs it.
    static HANDLER: Mutex<()> = Mutex::new(());

    extern "C" fn count(_: libc::c_int) {
        HANDLED.fetch_add(1, Ordering::SeqCst);
    }

    /// Runs `blocked` on this thread and `peer` on another. `peer` is handed a function that
    /// waits for this thread to sit in its system call, then interrupts it: SIGUSR1, handled
    /// without SA_RESTART, so the call fails with EINTR.
    pub(crate) fn interrupting<T>(peer: impl FnOnce(&dyn Fn()) + Send + 'static, blocked: impl FnOnce() -> T) -> T {
        let _one = HANDLER.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        // SAFETY: sigaction is a plain C struct, valid when zero-filled (no flags, empty mask).
        let mut action: libc::sigaction = unsafe { std::mem::zeroed() };
        // SAFETY: as above.
        let mut old: libc::sigaction = unsafe { std::mem::zeroed() };
        action.sa_sigaction = count as extern "C" fn(libc::c_int) as libc::sighandler_t;
        // SAFETY: the handler only adds to an atomic.
        assert_eq!(unsafe { libc::sigaction(libc::SIGUSR1, &action, &mut old) }, 0);
        // SAFETY: pthread_self(3) takes nothing.
        let me = unsafe { libc::pthread_self() };
        let before = HANDLED.load(Ordering::SeqCst);
        let other = thread::spawn(move || {
            peer(&|| {
                thread::sleep(Duration::from_millis(100));
                // SAFETY: the signalled thread joins this one, so it is alive.
                assert_eq!(unsafe { libc::pthread_kill(me, libc::SIGUSR1) }, 0);
                thread::sleep(Duration::from_millis(100));
            });
        });
        let out = blocked();
        let joined = other.join();
        // SAFETY: `old` is what sigaction gave back above.
        assert_eq!(unsafe { libc::sigaction(libc::SIGUSR1, &old, std::ptr::null_mut()) }, 0);
        joined.unwrap();
        assert_eq!(HANDLED.load(Ordering::SeqCst), before + 1, "the signal never arrived");
        out
    }

    #[test]
    fn a_read_a_signal_interrupted_is_retried() {
        let dir = TempPath::dir("ipc-eintr");
        let socket = dir.join("alpheus-launcher.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        let reply = interrupting(
            move |interrupt| {
                let (mut conn, _) = listener.accept().unwrap();
                let mut request = vec![0; encode_request(&Request::Toggle).len()];
                conn.read_exact(&mut request).unwrap();
                interrupt();
                // A client that gave up has hung up: its own result says why.
                let _ = conn.write_all(&encode_reply(&Reply::Done));
            },
            || exchange(&socket, &Request::Toggle, Duration::from_secs(5)),
        );
        assert_eq!(reply.unwrap(), Reply::Done);
    }
}
