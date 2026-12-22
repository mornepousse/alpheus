//! What every popup names: where it hangs, how it is placed, which module opens it and what it
//! paints with.

mod anchor;
mod module_popup;
mod paint_ctx;
mod placement;

pub use anchor::Anchor;
pub use module_popup::ModulePopup;
pub use paint_ctx::PaintCtx;
pub use placement::Placement;
