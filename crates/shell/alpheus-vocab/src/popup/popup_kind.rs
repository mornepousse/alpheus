//! What a popup is, for the rules between kinds.
//!
//! See: docs/features/bar.md

use super::module_popup::ModulePopup;

/// What a popup is, for the rules between kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupKind {
    Module(ModulePopup),
    Menu,
    Tooltip,
}

impl PopupKind {
    /// The quick panel, which the owners name often.
    pub const QUICK: PopupKind = PopupKind::Module(ModulePopup::Quick);
    /// The calendar.
    pub const CALENDAR: PopupKind = PopupKind::Module(ModulePopup::Calendar);

    /// Whether it takes a grab (and so the keyboard): everything but a tooltip.
    pub fn grabs(self) -> bool {
        self != PopupKind::Tooltip
    }
}
