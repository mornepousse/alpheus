//! `Boxed`, a boxed surface's content with the bar's targets.
//!
//! It sits beside the shape words of `alpheus-surface`.

use crate::layout::target::Target;
pub use alpheus_surface::boxed::{Edge, Graph, Series, Shape, ShapeKind, boxed, padded};

/// A boxed surface's content with the bar's zone targets.
pub type Boxed = alpheus_surface::boxed::Boxed<Target>;
