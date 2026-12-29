//! `DaemonPortal`, the client of the daemon's `portal login` verb.

use crate::backends::portal::Portal;
use alpheus_common::backends::daemon;
use alpheus_common::launcher_ipc::request::Request;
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
