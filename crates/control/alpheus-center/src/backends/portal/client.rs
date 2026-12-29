//! `DaemonPortal`, the client of the daemon's `portal login` verb.

use crate::backends::portal::Portal;
use alpheus_ipc::backends::daemon;
use alpheus_ipc::launcher_ipc::request::Request;
use std::path::PathBuf;

/// The client of the daemon's `portal login` verb.
pub struct DaemonPortal {
    socket: PathBuf,
}

impl DaemonPortal {
    pub fn new(socket: PathBuf) -> Self {
        DaemonPortal { socket }
    }
}

impl Portal for DaemonPortal {
    fn login(&self) -> Result<(), String> {
        daemon::done(&self.socket, &Request::PortalLogin)
    }
}
