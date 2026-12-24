//! `UnitAction`, what the Diag tab may do to a user unit.

/// What a unit action does (the only two the tab offers).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitAction {
    Restart,
    ResetFailed,
}
