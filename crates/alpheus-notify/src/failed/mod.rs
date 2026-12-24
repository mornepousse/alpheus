//! The failed-units module's pure half: the total of the two managers' counts, and the notice's rule.
//!
//! Never: read a bus, a file or a clock, or start anything; it only works on the counts it is handed.
//! See: docs/features/failed.md, docs/decisions.md ("A source that is down is not a state", "The
//!   failed-units notice waits for both managers")

pub mod notice;
pub mod out;

// What the daemon names from outside the notice's own glue (the root's routes, the bar's start).
pub use notice::{Notice, notice_wanted};
pub use out::Out;

#[cfg(test)]
mod tests;
