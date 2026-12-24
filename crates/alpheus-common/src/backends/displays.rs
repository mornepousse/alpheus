//! Displays: asked of the alpheus daemon, which owns the compositor's output
//! management, over the launcher's owner-only socket.
//! Never the compositor directly, never a command.
//!
//! Never:
//! - call the service behind the tool: the tool is the interface, and a missing one leaves the row
//!   or the tab empty rather than failing;
//! - run anything in a test: the fake executor answers (AGENTS.md).
//!
//! See: docs/features/control-center.md, docs/install.md (the tools), docs/compositors.md (the workspace command's contract).

pub use super::daemon::NOT_RUNNING;
use super::daemon::UNEXPECTED;
use super::daemon::{ask, done};
use crate::displays::step::Step;
use crate::displays::wire::{Snapshot, decode_snapshot, encode_desired};
use crate::launcher_ipc::{Reply, Request};
use std::path::PathBuf;

pub trait Displays: Send + Sync {
    /// The daemon's heads and its trial, from memory.
    fn snapshot(&self) -> Result<Snapshot, String>;
    /// Tries `steps` (the outputs that change): answered once the compositor has, a 15 s trial
    /// then open in the daemon.
    fn try_(&self, steps: &[Step]) -> Result<(), String>;
    /// Keeps the trial that is open.
    fn keep(&self) -> Result<(), String>;
    /// Reverts the trial that is open.
    fn revert(&self) -> Result<(), String>;
}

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
