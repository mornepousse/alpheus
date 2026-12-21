//! What a popup is, for the rules between kinds.

use super::*;

/// What a popup is, for the rules between kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PopupKind {
    Module(ModulePopup),
    Menu,
    Tooltip,
}

impl PopupKind {
    /// The kind of a body.
    pub(crate) fn of(body: &PopupBody) -> PopupKind {
        match (body.module_popup(), body) {
            (Some(m), _) => PopupKind::Module(m),
            (None, PopupBody::Tooltip(_)) => PopupKind::Tooltip,
            (None, _) => PopupKind::Menu,
        }
    }

    /// Whether it takes a grab (and so the keyboard): everything but a tooltip.
    pub(crate) fn grabs(self) -> bool {
        self != PopupKind::Tooltip
    }
}
