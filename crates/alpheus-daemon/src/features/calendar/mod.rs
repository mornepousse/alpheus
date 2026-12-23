//! The calendar popup: the month it draws (`month/`) and the feature's object on `App`.

pub mod app;
use alpheus_popups::calendar as month;
pub(crate) use app::{CalendarApp, Out};
pub use month::*;
