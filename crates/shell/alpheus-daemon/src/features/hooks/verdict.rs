//! `Verdict`, what `Hooks::fire` decides about one event.

use crate::features::hooks::fire::Fire;
use crate::features::hooks::hook_id::HookId;

/// What `Hooks::fire` decides about one event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Run(Fire),
    /// The bucket ran dry: said once per episode, for one log line.
    Throttled(HookId),
    /// Nothing to do: no hook set, inside the quiet window, or already said to be throttled.
    Dropped,
}
