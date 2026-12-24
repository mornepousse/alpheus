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

pub mod client;

pub use crate::backends::daemon::NOT_RUNNING;
use crate::displays::step::Step;
use crate::displays::wire::Snapshot;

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
