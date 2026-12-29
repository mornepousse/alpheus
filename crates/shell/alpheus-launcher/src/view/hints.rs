//! `Hint`, a footer's offer of keys, and the capsules it is drawn in.

use crate::state::launcher::Launcher;
use crate::state::origin::Origin;
use crate::view::render::ring_shape;
use alpheus_bar::layout::grid::style::Style;
use alpheus_bar::layout::grid::tint::Tint;
use alpheus_bar::layout::grid::{Grid, text_width};
use alpheus_bar::widgets::boxed::{Shape, ShapeKind};

/// A footer's offer: keys, each in its capsule, then what they do.
pub(super) type Hint = (&'static [&'static str], &'static str);

/// The Tools footer below the panel's home (which draws its own): the root's keys, a level's own.
pub(super) fn tools_hints(l: &Launcher) -> &'static [Hint] {
    let Some(t) = l.tools() else { return &[] };
    // ← does nothing at the root; Backspace goes back to All only in a Mod+Space open.
    if t.at_root() && l.origin == Origin::Apps {
        &[(&["⏎"], "Open"), (&["⌫"], "All"), (&["Esc"], "Close")]
    } else if t.at_root() {
        &[(&["⏎"], "Open"), (&["Esc"], "Close")]
    } else if t.prompting() {
        &[(&["⏎"], "Run"), (&["Esc"], "Back")]
    } else {
        &[(&["⏎"], "Open"), (&["←", "Esc"], "Back")]
    }
}

/// `hints` left-aligned on row `y` from column `start`: each group's capsules one blank cell
/// apart, its label after them, three cells to the next group; a group that does not fit before
/// `end` is left out with the ones after it.
pub(super) fn key_hints(g: &mut Grid, shapes: &mut Vec<Shape>, y: usize, start: u16, end: u16, hints: &[Hint]) -> u16 {
    let mut x = start;
    for (keys, label) in hints {
        let need = keys.iter().map(|k| text_width(k) + 3).sum::<u16>() + text_width(label);
        if x + need > end {
            break;
        }
        for k in *keys {
            x = capsule(g, shapes, y, x, end, k, ShapeKind::Chip(Tint::Pill)) + 1;
        }
        x = g.write(x, end, label, Style::MUTED) + 3;
    }
    x
}

/// A key capsule on row `y` from column `x`: `key` dim between two blank cells, on a chip of
/// `tint`. The column after it; nothing drawn when it does not fit before `end`.
pub(super) fn capsule(g: &mut Grid, shapes: &mut Vec<Shape>, y: usize, x: u16, end: u16, key: &str, kind: ShapeKind) -> u16 {
    let w = text_width(key) + 2;
    if x + w > end {
        return x;
    }
    shapes.push(ring_shape(y, x, w, 1, kind));
    g.write(x + 1, x + w - 1, key, Style::MUTED);
    x + w
}
