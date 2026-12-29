//! `SocketPoke`, `failed-refresh` on the daemon's owner-only launcher socket.

use crate::backends::diagnostics::poke::DaemonPoke;
use crate::backends::diagnostics::poke_answer::PokeAnswer;
use alpheus_common::launcher_ipc::client::exchange_waiting;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::text::clean_line;
use std::path::PathBuf;

/// `failed-refresh` on the daemon's owner-only launcher socket.
pub struct SocketPoke {
    socket: PathBuf,
}

impl SocketPoke {
    pub fn new(socket: PathBuf) -> Self {
        SocketPoke { socket }
    }
}

impl DaemonPoke for SocketPoke {
    fn failed_refresh(&self) -> PokeAnswer {
        let request = Request::FailedRefresh;
        match exchange_waiting(&self.socket, &request, request.reply_timeout()) {
            Ok(Reply::Done) => PokeAnswer::Done,
            Ok(Reply::Error(e)) => PokeAnswer::Unreachable(clean_line(&e, 120)),
            Ok(_) => PokeAnswer::Unreachable("unexpected answer from the alpheus daemon".into()),
            Err(e) => PokeAnswer::Unreachable(match e.kind() {
                std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused => "the alpheus daemon is not running".into(),
                _ => clean_line(&e.to_string(), 120),
            }),
        }
    }
}
