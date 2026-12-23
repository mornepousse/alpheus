//! The on-screen display: its model (`alpheus-status`, `osd/`) and the feature's object on `App`.

mod app;
use alpheus_status::osd as pill;
pub(crate) use app::{OsdApp, Out, osd_expire};
#[cfg(test)]
pub(crate) use pill::GRACE;
#[cfg(test)]
pub(crate) use pill::{BRIGHTNESS, MIC_OFF, MIC_ON};
pub(crate) use pill::{Heard, Osd, Pill, describe, rows, timeout};
