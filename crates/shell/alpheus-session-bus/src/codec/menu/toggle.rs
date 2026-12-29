//! `Toggle`, the mark a menu entry carries.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toggle {
    Checkmark,
    Radio,
}
