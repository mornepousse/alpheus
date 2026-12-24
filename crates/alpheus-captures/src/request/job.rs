//! `Job`, one capture: a scope and a goal.
//!
//! Never: log, or panic.
//! See: docs/features/captures.md

use crate::request::goal::Goal;
use crate::request::scope::Scope;

/// One capture: a scope and a goal.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Job {
    pub scope: Scope,
    pub goal: Goal,
}
