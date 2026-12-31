//! The daemon's socket as the control center's backends use it: one request, one reply.
//!
//! The socket is the owner-only one of the runtime directory (`launcher_ipc`). Every error is a
//! sentence the tab shows as it is.
//!
//! Never:
//! - spell the socket's path out: the caller hands `launcher_ipc::socket::socket_path`'s;
//! - call a tool: the daemon answers from its memory.
//!
//! See: docs/cli.md (the socket), docs/features/control-center.md.

use crate::launcher_ipc::client::exchange_waiting;
use crate::launcher_ipc::reply::Reply;
use crate::launcher_ipc::request::Request;
use std::io::ErrorKind;
use std::path::Path;

pub const NOT_RUNNING: &str = "the alpheus daemon is not running";
/// What the control center says of a daemon that does not know a verb (an upgrade not followed by
/// a restart).
pub const OLDER: &str = "the alpheus daemon is older than the control center; restart it";
pub const UNEXPECTED: &str = "unexpected answer from the alpheus daemon";

/// Sends `request` and reads its reply: an error reply is the `Err`, no socket is `NOT_RUNNING`.
pub fn ask(socket: &Path, request: &Request) -> Result<Reply, String> {
    let reply = exchange_waiting(socket, request, request.reply_timeout()).map_err(|e| match e.kind() {
        ErrorKind::NotFound | ErrorKind::ConnectionRefused => NOT_RUNNING.to_string(),
        _ => e.to_string(),
    })?;
    match reply {
        Reply::Error(e) if is_older_refusal(&e) => Err(OLDER.into()),
        Reply::Error(e) => Err(e),
        r => Ok(r),
    }
}

/// Whether `error` is what the daemon makes of a request or a word it does not know:
/// `malformed request: unknown request "x"`, or `unknown <kind> word "x"`. Any other refusal
/// (`not yet` included) is the daemon's own.
pub fn is_older_refusal(error: &str) -> bool {
    let Some(rest) = error.strip_prefix("malformed request: unknown ") else { return false };
    let mut words = rest.split(' ');
    matches!((words.next(), words.next()), (Some("request"), Some(_)) | (Some(_), Some("word")))
}

/// `ask`, for a verb answered Done.
pub fn done(socket: &Path, request: &Request) -> Result<(), String> {
    match ask(socket, request)? {
        Reply::Done => Ok(()),
        _ => Err(UNEXPECTED.into()),
    }
}

/// A daemon of one connection on a socket in the test's own directory: it reads one request,
/// answers `reply` and hands the request back.
#[cfg(any(test, feature = "testing"))]
#[allow(clippy::unwrap_used, reason = "a test double: a broken socket must fail its test")]
pub fn serve(dir: &Path, reply: Reply) -> (std::path::PathBuf, std::thread::JoinHandle<Request>) {
    use crate::launcher_ipc::decode::RequestDecoder;
    use crate::launcher_ipc::encode::encode_reply;
    use std::io::{Read, Write};
    use std::os::unix::net::UnixListener;
    let socket = dir.join("alpheus-launcher.sock");
    let _ = std::fs::remove_file(&socket);
    let listener = UnixListener::bind(&socket).unwrap();
    let h = std::thread::spawn(move || {
        let (mut conn, _) = listener.accept().unwrap();
        let mut decoder = RequestDecoder::new();
        let mut chunk = [0u8; 4096];
        let request = loop {
            let n = conn.read(&mut chunk).unwrap();
            assert!(n > 0, "the client hung up before a whole request");
            if let Some(r) = decoder.feed(&chunk[..n]).unwrap() {
                break r;
            }
        };
        conn.write_all(&encode_reply(&reply)).unwrap();
        request
    });
    (socket, h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alpheus_common::temp_path::TempPath;

    /// The refusals of an older daemon, as the decoder words them (`launcher_ipc`'s tests pin
    /// the shapes), and what is not one.
    #[test]
    fn an_older_daemon_is_told_by_its_unknown_word_or_request() {
        for older in [
            "malformed request: unknown request \"battery\"",
            "malformed request: unknown request \"night-light\"",
            "malformed request: unknown shield word \"devices\"",
            "malformed request: unknown request \"shield\"",
        ] {
            assert!(is_older_refusal(older), "{older}");
        }
        for ordinary in [
            "not yet",
            "malformed request: shield device id out of range: \"99\"",
            "no such blocked device",
            "unknown request \"battery\"",
            "",
        ] {
            assert!(!is_older_refusal(ordinary), "{ordinary}");
        }
    }

    #[test]
    fn the_daemons_refusals_are_older_or_shown_as_they_are() {
        let dir = TempPath::dir("daemon-ask");
        for (said, shown) in [
            ("malformed request: unknown request \"battery\"", OLDER),
            ("malformed request: unknown shield word \"devices\"", OLDER),
            ("not yet", "not yet"),
        ] {
            let (socket, h) = serve(&dir, Reply::Error(said.into()));
            assert_eq!(ask(&socket, &Request::Battery), Err(shown.to_string()));
            h.join().unwrap();
        }
    }
}
