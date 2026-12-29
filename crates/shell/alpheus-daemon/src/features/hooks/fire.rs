//! `Fire`, what to run for an event: the argv and the variables.

use crate::features::hooks::hook_id::HookId;
use alpheus_common::exec::argv::Argv;

/// What to run: the hook's argv and the event's variables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fire {
    pub id: HookId,
    pub argv: Argv,
    pub env: Vec<(&'static str, String)>,
    /// The hook variables `env` leaves unset: removed from the inherited environment.
    pub unset: Vec<&'static str>,
}
