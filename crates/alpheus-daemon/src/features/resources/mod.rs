//! The resources popup: the rows it draws (`rows/`) and the feature's object on `App`.

pub mod app;
use alpheus_popups::resources as rows;
pub(crate) use app::{ResourcesApp, resources_opened};
#[cfg(test)]
pub(crate) use rows::monitor_row;
pub(crate) use rows::{ResourcesAction, ResourcesPopup};
