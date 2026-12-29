//! `DndState`, what the daemon's do-not-disturb file says.

/// What the daemon's file says: whether do-not-disturb is on and, for a timed one, the Unix time
/// it ends.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DndState {
    pub on: bool,
    pub until: Option<i64>,
}
