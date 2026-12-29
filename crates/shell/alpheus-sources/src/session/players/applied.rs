//! `Applied`, what `Players::apply` did.

use crate::session::players::need::Need;

/// What `Players::apply` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Applied {
    pub need: Need,
    /// Something the bar or the popup shows moved: the status, the track or a capability. Never for
    /// Rate, Volume or a value repeated (the view is rebuilt only then).
    pub visible: bool,
}
