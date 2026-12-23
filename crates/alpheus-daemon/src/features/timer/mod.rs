//! The focus timer: its model, popup and shutdown countdown (`model/`) and the feature's object on `App`.

pub mod app;
use alpheus_timer::model;
pub use model::{BREAK, Change, End, Lengths, MAX_MS, MINUTE_MS, Phase, Run, Timer, chip_with_shutdown, incoming, length_text, saved_pair};
pub use model::{lockscreen, popup, shutdown, steps};
