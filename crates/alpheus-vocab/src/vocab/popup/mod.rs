//! What every popup names: where it hangs, how it is placed and which module opens it; and the
//! surfaces that take the screen alone.
//!
//! See: docs/features/bar.md

mod module_popup;
mod placement;
mod popup_kind;

pub use module_popup::ModulePopup;
pub use placement::Placement;
pub use popup_kind::PopupKind;

/// Where a popup hangs: the bar of `output`, under cells [start, end) of its grid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anchor {
    pub output: String,
    pub start: u16,
    pub end: u16,
}

/// The surfaces that take the screen alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayKind {
    Launcher,
    Notes,
    Select,
    Pick,
}
