//! `Step`, one output's change.

use super::active::Active;

/// One output's change: set (`Some`) or disable (`None`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub output: String,
    pub active: Option<Active>,
}
