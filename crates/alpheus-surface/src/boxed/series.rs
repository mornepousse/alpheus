//! One series of a graph: points in permille, oldest first.

use crate::grid::tint::Tint;

/// Points in permille (0..=1000), `points.len()` columns, oldest first: the last one at the right
/// edge, the width split evenly over the columns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Series {
    pub points: Vec<Option<u16>>,
    pub ink: Tint,
    pub fill: bool,
}
