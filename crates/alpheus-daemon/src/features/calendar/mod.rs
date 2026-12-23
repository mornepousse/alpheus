//! The calendar popup: the month it draws (`month/`) and the feature's object on `App`.

pub mod app;
pub(crate) use app::{CalendarApp, Out};
mod month;
pub use month::*;
