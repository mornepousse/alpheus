//! The on-screen display: its model (`pill/`) and the feature's object on `App`.

mod app;
use alpheus_status::osd as pill;
pub(crate) use app::{OsdApp, Out, osd_expire};
pub use pill::*;
