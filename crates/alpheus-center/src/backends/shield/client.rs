//! `DaemonShield`, the client of the daemon's `shield` verbs.

use crate::backends::shield::Shield;
use alpheus_common::backends::daemon::{self, UNEXPECTED};
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::launcher_ipc::verbs::shield::ShieldVerb;
use alpheus_common::wire::shield::{ShieldBody, decode};
use std::path::PathBuf;

/// The client of the daemon's `shield` verbs.
pub struct DaemonShield {
    socket: PathBuf,
}

impl DaemonShield {
    pub fn new(socket: PathBuf) -> Self {
        DaemonShield { socket }
    }
}

impl Shield for DaemonShield {
    fn devices(&self) -> Result<ShieldBody, String> {
        match daemon::ask(&self.socket, &Request::ShieldDevices)? {
            Reply::ShieldDevices(body) => decode(&body).map_err(|e| format!("unreadable Shield state from the daemon: {e}")),
            _ => Err(UNEXPECTED.into()),
        }
    }

    fn toggle(&self) -> Result<(), String> {
        daemon::done(&self.socket, &Request::Shield(ShieldVerb::Toggle))
    }

    fn allow(&self, id: u32) -> Result<(), String> {
        daemon::done(&self.socket, &Request::ShieldAllowId(id))
    }
}
