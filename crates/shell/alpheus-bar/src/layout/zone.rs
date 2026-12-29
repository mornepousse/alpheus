//! `Zone`, a span of the bar's grid and the target a click on it reaches.

use crate::layout::target::Target;

/// A zone of the bar's grid.
pub type Zone = alpheus_surface::grid::zone::Zone<Target>;
