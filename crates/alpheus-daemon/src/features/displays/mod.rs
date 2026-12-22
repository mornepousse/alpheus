//! The displays: the screens' layout through the compositor's output-management protocol, profiles on hotplug.
//! See: docs/features/displays.md

pub mod app;
pub mod control;
pub mod model;
pub mod wlr;
pub(crate) use app::{Out, OutputsApp, unavailable};
pub(crate) use control::Event;
pub(crate) use model::Head;
