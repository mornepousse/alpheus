//! `Shape`, how the controls are cut: the bar's `style` of theme.toml, read for the control center.

use alpheus_common::theme::settings::style::BarStyle;
use alpheus_common::theme::settings::style::family::Family;

/// How controls are cut, from theme.toml's `style`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Shape {
    /// flat: square fills.
    #[default]
    Flat,
    /// islands: round caps, rounded frames.
    Round,
    /// powerline: arrow tips.
    Arrow,
    /// underline: no fills, coloured text over a line.
    Line,
    /// floating: double frames and drop shadows.
    Float,
}

impl Shape {
    /// The shape of a bar style: the plain styles are square, with the line and arrows of their
    /// own; a band floats; the split ones are round.
    pub fn of(style: BarStyle) -> Shape {
        match style.family() {
            Family::Plain => match style {
                BarStyle::Underline => Shape::Line,
                BarStyle::Powerline | BarStyle::PowerlineRound => Shape::Arrow,
                _ => Shape::Flat,
            },
            Family::Band => Shape::Float,
            Family::Split => Shape::Round,
        }
    }
}
