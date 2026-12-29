//! What the selector's tests share: the modifiers, a rectangle, a drag.

use crate::pixels::rect::Rect;
use crate::select::sel_input::SelInput;
use crate::select::selection::Selection;
use alpheus_surface::keys::mods::Mods;

pub(super) const NONE: Mods = Mods { ctrl: false, shift: false, alt: false, logo: false };
pub(super) const SHIFT: Mods = Mods { ctrl: false, shift: true, alt: false, logo: false };
pub(super) const CTRL: Mods = Mods { ctrl: true, shift: false, alt: false, logo: false };

pub(super) fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    Rect { x, y, width, height }
}

/// A selection on a 1000 × 600 output with a drag from (100, 100) to (300, 250), button down.
pub(super) fn dragged() -> Selection {
    let mut s = Selection::new(1000, 600);
    s.apply(SelInput::Press(100, 100));
    s.apply(SelInput::Motion(300, 250));
    s
}
