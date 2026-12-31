//! Tests of the calendar's model: the grid of each month with Monday or Sunday first, the week
//! numbers, the ISO week at the edges of a year, month scrolling, the locale rule. No clock, no
//! locale read, no daemon.

mod dates;
mod ics;
mod locale;
mod month;
mod popup;
mod rrule;
mod support;
mod zones;
