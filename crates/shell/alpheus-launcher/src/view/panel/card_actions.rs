//! The action lines of a card: the picked one banded, each one's keys in capsules at the right.

use crate::view::hints::capsule;
use crate::view::render::ring_shape;
use crate::view::sheet::card::Card;
use alpheus_bar::layout::grid::Grid;
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::text_width;
use alpheus_bar::layout::grid::tint::Tint;
use alpheus_bar::layout::grid::truncate::truncate;
use alpheus_bar::widgets::boxed::{Shape, ShapeKind};

/// The card's action lines from row `y` on: the picked one banded, its keys in capsules at the right.
/// The row under the last line, or None when the card ran out of room.
pub(super) fn draw_actions(
    card: &Card,
    columns: (u16, u16),
    (grid, base): (&mut [Grid], usize),
    shapes: &mut Vec<Shape>,
    ((x, end), (mut y, bottom)): ((u16, u16), (usize, usize)),
) -> Option<usize> {
    for (i, action) in card.actions.iter().enumerate() {
        if y >= bottom {
            return None;
        }
        if card.picked == Some(i) {
            shapes.push(ring_shape(y, columns.0 + 1, columns.1.saturating_sub(columns.0 + 2), 1, ShapeKind::Band));
        }
        let mut kx = end;
        for key in action.keys.iter().rev().flatten() {
            kx = kx.saturating_sub(text_width(key) + 2);
            capsule(&mut grid[y - base], shapes, y, kx, kx + text_width(key) + 2, key, ShapeKind::Chip(Tint::Selection));
            kx = kx.saturating_sub(1);
        }
        grid[y - base].write(x, kx, &truncate(&action.label, kx.saturating_sub(x + 1)), Style::NORMAL);
        y += 1;
    }
    Some(y)
}
