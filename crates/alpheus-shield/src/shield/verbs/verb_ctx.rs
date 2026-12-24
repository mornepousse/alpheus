//! `VerbCtx`, what the model knows when a verb arrives.

/// What the model knows when a verb arrives (`plan_verb`).
#[derive(Debug, Clone, Copy)]
pub struct VerbCtx {
    pub state: Option<bool>,
    /// An action runs (the slot is held).
    pub action_busy: bool,
    /// `blocked` is set.
    pub can_list: bool,
    /// `allow` is set.
    pub can_allow: bool,
}
