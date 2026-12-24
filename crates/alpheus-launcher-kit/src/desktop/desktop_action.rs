//! `DesktopAction`, one action of a desktop entry.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopAction {
    pub key: String,
    pub name: String,
    pub exec: String,
}
