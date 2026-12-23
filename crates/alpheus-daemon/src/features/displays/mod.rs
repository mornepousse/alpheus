//! The displays: the screens' layout through the compositor's output-management protocol, profiles on hotplug.
//! See: docs/features/displays.md

pub mod app;
pub use alpheus_displays::control;
pub use alpheus_displays::model;
pub mod wlr;
pub(crate) use app::{Out, OutputsApp};
