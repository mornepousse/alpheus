//! A boxed surface's content: rows of cells and the pixel shapes, lines and graphs around them.
//!
//! Never:
//! - draw: the painter (`paint::GridPaint::paint_boxed`) does, from this description;
//! - name a click's target: rows are `Grid<T>` of the caller's own target.
//!
//! See: docs/ARCHITECTURE.md ("The core").

pub mod content;
pub mod edge;
pub mod graph;
pub mod series;
pub mod shape;
pub mod shape_kind;
