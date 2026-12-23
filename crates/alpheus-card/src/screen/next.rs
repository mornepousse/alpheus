//! `Next`, what the shell does after a driver answered.

/// What the shell does after a driver answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    Stay,
    Redraw,
    Hide,
    Exit(i32),
}
