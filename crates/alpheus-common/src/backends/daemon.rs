//! The alpheus daemon's socket as the control center's backends use it: one request, one reply,
//! the owner-only socket of the runtime directory (`launcher_ipc`). Every error is a sentence the
//! tab shows as it is.
//!
//! Never:
//! - spell the socket's path out: the caller hands `launcher_ipc::socket_path`'s;
//! - call a tool: the daemon answers from its memory.
//!
//! See: docs/cli.md (the socket), docs/features/control-center.md.

use crate::launcher_ipc::{Reply, Request, exchange_waiting};
use std::io::ErrorKind;
use std::path::Path;

pub const NOT_RUNNING: &str = "the alpheus daemon is not running";
pub(crate) const UNEXPECTED: &str = "unexpected answer from the alpheus daemon";

/// Sends `request` and reads its reply: an error reply is the `Err`, no socket is `NOT_RUNNING`.
pub(crate) fn ask(socket: &Path, request: &Request) -> Result<Reply, String> {
    let reply = exchange_waiting(socket, request, request.reply_timeout()).map_err(|e| match e.kind() {
        ErrorKind::NotFound | ErrorKind::ConnectionRefused => NOT_RUNNING.to_string(),
        _ => e.to_string(),
    })?;
    match reply {
        Reply::Error(e) => Err(e),
        r => Ok(r),
    }
}

/// `ask`, for a verb answered Done.
pub(crate) fn done(socket: &Path, request: &Request) -> Result<(), String> {
    match ask(socket, request)? {
        Reply::Done => Ok(()),
        _ => Err(UNEXPECTED.into()),
    }
}
