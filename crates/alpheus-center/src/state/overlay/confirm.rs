//! `Confirm`, the open confirmation.

use crate::state::overlay::asked::Asked;

/// The power confirmation box (`Overlay::Confirm`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Confirm {
    pub action: Asked,
    /// Focus starts on "Cancel": Enter by reflex powers nothing off.
    pub yes_focused: bool,
}
