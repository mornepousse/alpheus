//! `Trial`, a trial in progress: applied, not kept yet.

use alpheus_ipc::displays::plan::Plan;
use std::time::Instant;

/// A trial in progress: applied (or being applied), not kept yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trial {
    pub title: String,
    pub plan: Plan,
    pub summary: Vec<String>,
    /// "Bravo missing, ignored".
    pub notes: Vec<String>,
    /// The plan touches a DisplayLink output.
    pub displaylink: bool,
    /// End of the countdown, on the tab's own clock, brought forward by the daemon's
    /// `seconds left`; `None` until the daemon has answered the try.
    pub deadline: Option<Instant>,
    /// Remaining seconds shown.
    pub remaining: u64,
}
