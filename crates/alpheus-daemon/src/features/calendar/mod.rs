//! The calendar popup: the month it draws (`alpheus-popups`, `calendar/`) and the feature's object on `App`.

pub mod app;
use alpheus_popups::calendar as month;
pub(crate) use app::{CalendarApp, Out};
pub(crate) use month::Calendar;
pub use month::{MONDAY, locale_first_day};
