//! `Counts`, what a read of the states found.

/// How many states a menu's reads found so far, carried across a preempted job's slices so the
/// last one logs the whole menu's totals.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub on: usize,
    pub off: usize,
    pub unknown: usize,
}
