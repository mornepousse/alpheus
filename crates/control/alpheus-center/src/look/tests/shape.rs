//! Tests of `Shape` (`shape.rs`): the shape each bar style gives the controls.

use alpheus_common::theme::settings::style::BarStyle;
use alpheus_common::theme::settings::style::family::Family;

use super::super::shape::Shape;

#[test]
fn shape_of_each_style() {
    use BarStyle as B;
    for style in B::ALL {
        let want = match style {
            B::Underline => Shape::Line,
            B::Powerline | B::PowerlineRound => Shape::Arrow,
            s if s.family() == Family::Plain => Shape::Flat,
            s if s.family() == Family::Band => Shape::Float,
            _ => Shape::Round,
        };
        assert_eq!(Shape::of(style), want, "{style:?}");
    }
    assert_eq!(Shape::of(B::Flat), Shape::Flat);
    assert_eq!(Shape::of(B::Islands), Shape::Round);
    assert_eq!(Shape::of(B::Floating), Shape::Float);
}
