//! The displays: the screens' layout through the compositor's output-management protocol, profiles on hotplug.
//! See: docs/features/displays.md

mod actions;
pub mod app;
mod links;
mod profiles_file;
pub mod wlr;
pub(crate) use app::{Out, OutputsApp};

#[cfg(test)]
mod tests;
