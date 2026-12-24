//! `DaemonPoke`, the daemon asked to re-read its failed-units count.

use crate::backends::diagnostics::poke_answer::PokeAnswer;

/// Asks the alpheus daemon to re-read its failed-units count (after an action).
pub trait DaemonPoke: Send + Sync {
    fn failed_refresh(&self) -> PokeAnswer;
}
