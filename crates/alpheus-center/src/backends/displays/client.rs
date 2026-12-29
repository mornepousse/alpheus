//! `DaemonDisplays`, the client of the daemon's `outputs` verbs.

use crate::backends::displays::Displays;
use alpheus_common::backends::daemon::UNEXPECTED;
use alpheus_common::backends::daemon::{ask, done};
use alpheus_common::displays::step::Step;
use alpheus_common::displays::wire::{Snapshot, decode_snapshot, encode_desired};
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use std::path::PathBuf;

/// The client of the daemon's `outputs` verbs. Every error is a sentence the tab shows as is.
pub struct DaemonDisplays {
    socket: PathBuf,
}

impl DaemonDisplays {
    pub fn new(socket: PathBuf) -> Self {
        DaemonDisplays { socket }
    }

    fn ask(&self, request: &Request) -> Result<Reply, String> {
        ask(&self.socket, request)
    }

    fn done(&self, request: &Request) -> Result<(), String> {
        done(&self.socket, request)
    }
}

impl Displays for DaemonDisplays {
    fn snapshot(&self) -> Result<Snapshot, String> {
        match self.ask(&Request::Outputs)? {
            Reply::Outputs(body) => decode_snapshot(&body).map_err(|e| format!("unreadable displays from the daemon: {e}")),
            _ => Err(UNEXPECTED.into()),
        }
    }

    fn try_(&self, steps: &[Step]) -> Result<(), String> {
        self.done(&Request::OutputsTry(encode_desired(steps)))
    }

    fn keep(&self) -> Result<(), String> {
        self.done(&Request::OutputsKeep)
    }

    fn revert(&self) -> Result<(), String> {
        self.done(&Request::OutputsRevert)
    }
}
