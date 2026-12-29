//! `TrialState`, where a trial of a displays change stands.

use super::trial_end::TrialEnd;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrialState {
    None,
    /// A configuration is with the compositor (a try, a revert, a keep's cap, a profile), or its
    /// answer came and the heads reported do not show it yet: the snapshot's outputs may be
    /// stale, and an end waits for it.
    Busy,
    /// A trial is waiting for Keep or Revert.
    Open {
        seconds_left: u32,
    },
    Ended(TrialEnd),
}
