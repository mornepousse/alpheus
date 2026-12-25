//! Local time with no dependency: a wall clock to a Unix time, and the local date, formatted.
//!
//! `wall_clock` turns the wall clock into a Unix time; `clock` gives the local date and its
//! strftime-style formatting.

pub mod clock;
pub mod wall_clock;

// The one re-export of this crate's tree: the daemon calls `unix_secs` inline at a dozen places, and
// the file's name in the path wrapped two of them, which `no_function_nests_deeper_than_the_ceiling`
// (`quick_action`, 5 for 4) and `the_clock_rechecks_a_timed_dnd` refuse.
pub use wall_clock::unix_secs;

#[cfg(test)]
mod tests;
