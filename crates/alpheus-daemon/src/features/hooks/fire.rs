//! `Fire`, what to run for an event: the argv and the variables.

use crate::features::hooks::hook_id::HookId;

/// What to run: the hook's argv and the event's variables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fire {
    pub id: HookId,
    pub argv: Vec<String>,
    pub env: Vec<(&'static str, String)>,
    /// The hook variables `env` leaves unset: removed from the inherited environment.
    pub unset: Vec<&'static str>,
}
