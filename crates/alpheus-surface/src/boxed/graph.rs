//! A graph over a rectangle of cells, drawn in pixels.

use super::series::Series;

/// A graph over a rectangle of cells of a `Boxed` (in its own coordinates, after `boxed` drops
/// the ring: set it after calling `boxed`), drawn in pixels by the painter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Graph {
    pub row: usize,
    pub col: u16,
    pub width: u16,
    pub rows: u16,
    pub series: Vec<Series>,
}
