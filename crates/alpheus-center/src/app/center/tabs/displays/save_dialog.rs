//! `SaveDialog`, the dialog that names a profile to save.

/// "Save current": name entry, then confirmation if it already exists.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SaveDialog {
    pub name: String,
    pub replace: bool,
    pub yes_focused: bool,
}
