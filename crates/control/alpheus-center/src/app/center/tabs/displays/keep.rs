//! `Keep`, the "Keep these settings?" dialog.

/// The "Keep these settings?" dialog. The focus starts on Cancel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Keep {
    pub keep_focused: bool,
}
