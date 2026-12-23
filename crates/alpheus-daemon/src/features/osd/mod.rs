//! The on-screen display: its model (`pill/`) and the feature's object on `App`.

mod app;
pub(crate) use app::{OsdApp, Out, osd_expire};
mod pill;
pub use pill::*;
