//! The calendar's pure half: one month as a grid of cells, and the dates behind it, with no date crate.
//!
//! Never:
//! - read a clock: the caller passes today as a `LocalTime`;
//! - keep anything for later: no events, no network, no state outside a `Calendar`;
//! - start a thread or a process (a guardrail checks).
//!
//! See: docs/features/calendar.md,
//! and docs/decisions.md ("The calendar is written in English, like the clock", "The calendar's
//! first day comes from the locale, read at each open", "Calendar week numbers are ISO 8601").

pub mod dates;
pub mod locale;
pub mod month;
pub mod popup;

// What the daemon names from outside the calendar's own glue (the popups' kinds).
pub use locale::locale_first_day;
pub use popup::Calendar;

#[cfg(test)]
mod tests;
