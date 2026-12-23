//! What a popup is, for the rules between kinds.

use super::*;

/// The kind of a body.
pub(crate) fn popup_kind(body: &PopupBody) -> PopupKind {
    match (body.module_popup(), body) {
        (Some(m), _) => PopupKind::Module(m),
        (None, PopupBody::Tooltip(_)) => PopupKind::Tooltip,
        (None, _) => PopupKind::Menu,
    }
}
