//! `Boxed`, a boxed surface's content with the bar's targets.
//!
//! It sits beside the shape words of `alpheus-surface`.

use crate::layout::target::Target;
pub use alpheus_surface::boxed::{
    content::{boxed, padded},
    edge::Edge,
    graph::Graph,
    series::Series,
    shape::Shape,
    shape_kind::ShapeKind,
};

/// A boxed surface's content with the bar's zone targets.
pub type Boxed = alpheus_surface::boxed::content::Boxed<Target>;
