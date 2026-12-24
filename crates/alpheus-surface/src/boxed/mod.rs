//! A boxed surface's content: rows of cells and the pixel shapes, lines and graphs around them.
//!
//! Never:
//! - draw: the painter (`paint::GridPaint::paint_boxed`) does, from this description;
//! - name a click's target: rows are `Grid<T>` of the caller's own target.
//!
//! See: docs/ARCHITECTURE.md ("The core").

mod content;
mod edge;
mod graph;
mod series;
mod shape;
mod shape_kind;

pub use content::{Boxed, boxed, padded};
pub use edge::Edge;
pub use graph::Graph;
pub use series::Series;
pub use shape::Shape;
pub use shape_kind::ShapeKind;
