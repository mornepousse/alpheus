//! `Tint`, the role of the theme a cell is drawn in.

use crate::grid::hue::Hue;

/// A colour role, resolved per surface when painting (`painter::color`); see
/// docs/decisions.md ("The theme has 16 colour roles and 7 hues, and the frame colour is derived").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tint {
    /// The surface's own background: `bar_bg` on a bar, `popup_bg` on a popup or the launcher.
    Bg,
    Fg,
    FgDim,
    OnAccent,
    Accent,
    AccentContainer,
    Accent2,
    /// `pill_bg`: a raised cell of the bar (a visible, unfocused workspace).
    Pill,
    Selection,
    Warn,
    Error,
    Urgent,
    /// One of the theme's seven hues, for a module's icon or text.
    Hue(Hue),
}
