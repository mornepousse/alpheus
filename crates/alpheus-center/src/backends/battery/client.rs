//! `DaemonBattery`, the client of the daemon's `battery` verbs.

use crate::backends::battery::BatteryLimit;
use alpheus_common::backends::daemon::{self, UNEXPECTED};
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::wire::battery::{BatteryBody, decode};
use std::path::PathBuf;

/// The client of the daemon's `battery` verbs.
pub struct DaemonBattery {
    socket: PathBuf,
}

impl DaemonBattery {
    pub fn new(socket: PathBuf) -> Self {
        DaemonBattery { socket }
    }
}

impl BatteryLimit for DaemonBattery {
    fn read(&self) -> Result<BatteryBody, String> {
        match daemon::ask(&self.socket, &Request::Battery)? {
            Reply::Battery(body) => decode(&body).map_err(|e| format!("unreadable battery state from the daemon: {e}")),
            _ => Err(UNEXPECTED.into()),
        }
    }

    fn ask(&self, full: bool) -> Result<(), String> {
        daemon::done(&self.socket, &Request::BatteryAsk(full))
    }
}
