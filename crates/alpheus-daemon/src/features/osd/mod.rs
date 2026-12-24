//! The on-screen display: its model (`alpheus-status`, `osd/`) and the feature's object on `App`.

mod app;
pub(crate) use app::{OsdApp, Out, surface::osd_expire};
