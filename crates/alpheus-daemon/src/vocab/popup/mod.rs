//! What every popup names: where it hangs, how it is placed, which module opens it and what it
//! paints with.

mod anchor;
mod module_popup;
mod overlay_kind;
mod paint_ctx;
mod placement;
mod popup_kind;

pub use anchor::Anchor;
pub use module_popup::ModulePopup;
pub use overlay_kind::OverlayKind;
pub use paint_ctx::PaintCtx;
pub use placement::Placement;
pub use popup_kind::PopupKind;
