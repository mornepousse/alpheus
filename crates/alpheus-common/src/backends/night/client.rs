//! `DaemonNightLight`, the client of the daemon's `night-light` verbs.

use crate::backends::daemon::{self, UNEXPECTED};
use crate::backends::night::NightLight;
use crate::launcher_ipc::reply::Reply;
use crate::launcher_ipc::request::Request;
use crate::launcher_ipc::verbs::night_set::NightSet;
use crate::wire::night::{NightBody, decode};
use std::path::PathBuf;

/// The client of the daemon's `night-light` verbs.
pub struct DaemonNightLight {
    socket: PathBuf,
}

impl DaemonNightLight {
    pub fn new(socket: PathBuf) -> Self {
        DaemonNightLight { socket }
    }
}

impl NightLight for DaemonNightLight {
    fn read(&self) -> Result<NightBody, String> {
        match daemon::ask(&self.socket, &Request::NightLight)? {
            Reply::NightLight(body) => decode(&body).map_err(|e| format!("unreadable night light state from the daemon: {e}")),
            _ => Err(UNEXPECTED.into()),
        }
    }

    fn set(&self, to: NightSet) -> Result<(), String> {
        daemon::done(&self.socket, &Request::NightLightSet(to))
    }
}
