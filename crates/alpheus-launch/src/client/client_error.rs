//! `ClientError`, why an exchange with the daemon failed, and the exchange that tells it.

use alpheus_common::launcher_ipc::client::exchange_waiting;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use std::io::ErrorKind;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClientError {
    /// No socket, connection refused: "alpheus-demon is not running (no launcher socket at …)".
    /// `run` maps it to EXIT_UNREACHABLE.
    NotRunning(String),
    Protocol(String),
}

/// `launcher_ipc::exchange` with the wait each request has (no timeout for dmenu,
/// `CLIENT_REPLY_TIMEOUT` for most, longer for a displays trial), its errors told apart: a daemon
/// that is not running from a failed exchange.
pub fn exchange(socket: &Path, request: &Request) -> Result<Reply, ClientError> {
    exchange_waiting(socket, request, request.reply_timeout()).map_err(|e| match e.kind() {
        ErrorKind::NotFound | ErrorKind::ConnectionRefused => ClientError::NotRunning(e.to_string()),
        _ => ClientError::Protocol(e.to_string()),
    })
}
