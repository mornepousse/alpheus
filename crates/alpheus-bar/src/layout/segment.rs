//! `Segment`, what one module gives the layout: its pieces, its click zone, whether it stretches.

use crate::layout::grid::{Style, Target, text_width};
use crate::state::bar::Bar;
use crate::state::modules::ModuleRow as _;
use alpheus_config::config::ModuleId;

/// Minimum title width before it disappears.
const MIN_TITLE: u16 = 8;

pub struct Piece {
    pub text: String,
    pub style: Style,
    pub target: Option<Target>,
}

pub struct Segment {
    pub module: ModuleId,
    pub pieces: Vec<Piece>,
    pub elastic: bool,
    /// Click zone covering the whole segment (system modules); `None`: only
    /// the pieces' own zones (workspaces), or none (title, clock).
    pub target: Option<Target>,
    /// The block styles give this segment's block no hue (the neutral fill): a state wins over the
    /// hue (a paused media).
    pub withhold_hue: bool,
}

impl Segment {
    pub(crate) fn width(&self) -> u16 {
        self.pieces.iter().map(|p| text_width(&p.text)).fold(0, u16::saturating_add)
    }

    pub(super) fn min_width(&self) -> u16 {
        if self.elastic { MIN_TITLE } else { self.width() }
    }
}

pub(crate) fn piece(text: impl Into<String>, style: Style) -> Piece {
    Piece { text: text.into(), style, target: None }
}

/// A module's segment, or None if it has nothing to show. A segment with no click zone of its own
/// gets a `Passive` one when the module wants it (`wants_zone`): it adds no click.
pub(super) fn segment(bar: &Bar, m: ModuleId, output: &str) -> Option<Segment> {
    let mut s = m.spec().segment.and_then(|f| f(bar, output))?;
    if s.target.is_none() && wants_zone(bar, m) {
        s.target = Some(Target::Passive(m));
    }
    Some(s)
}

/// Whether `m` needs a zone over its cells: a button of it is bound (an empty `[bindings.<module>]`
/// table binds nothing, so it adds no zone), or it has a tooltip and `tooltips` is on.
pub(crate) fn wants_zone(bar: &Bar, m: ModuleId) -> bool {
    (bar.config.tooltips && m.spec().tooltip.is_some())
        || bar.config.bindings.get(&m).is_some_and(|b| b.buttons().iter().any(|(_, binding)| binding.is_some()))
}
