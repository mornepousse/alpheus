//! The privacy indicators as the bar holds them: the apps holding each device, what is captured,
//! and the merge of every source that says so.

mod capture;
mod indicator;
mod privacy;

pub use capture::Capture;
pub use indicator::{Indicator, MAX_NAMES};
pub use privacy::{CAMERA, MIC, OFF_DELAY, Privacy, RECORDER, SCREEN};
