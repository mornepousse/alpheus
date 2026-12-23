//! The resources popup: the rows it draws (`rows/`) and the feature's object on `App`.

pub mod app;
pub(crate) use app::{ResourcesApp, resources_opened};
mod rows;
pub use rows::*;
