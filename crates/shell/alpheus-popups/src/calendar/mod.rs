//! The calendar's pure half: one month as a grid of cells, optional local `.ics` events and world
//! clocks, and the dates behind them, with no date crate.
//!
//! Never:
//! - read a clock: the caller passes today as a `LocalTime` and Unix seconds;
//! - keep anything for later: no network, no state outside a `Calendar` (zones and events are read
//!   on open and dropped on close);
//! - start a thread or a process (a guardrail checks).
//!
//! See: docs/features/calendar.md,
//! and docs/decisions.md ("The calendar is written in English, like the clock", "The calendar's
//! first day comes from the locale, read at each open", "Calendar week numbers are ISO 8601").

pub mod dates;
pub mod ics;
pub mod locale;
pub mod month;
pub mod popup;
pub mod rrule;
pub mod zones;

// What the daemon names from outside the calendar's own glue (the popups' kinds).
pub use locale::locale_first_day;
pub use popup::Calendar;

#[cfg(test)]
mod tests;
