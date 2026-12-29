//! `Stack`, the rows of the lock's column, and the layout that places them.

use crate::screen::layout::GAPS;

/// The column's rows, physical px from the surface's top.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stack {
    pub clock_y: u32,
    pub date_y: u32,
    pub field_y: u32,
    pub caps_y: u32,
    /// Below Caps Lock's row: the field band is [field_y, bottom).
    pub bottom: u32,
}

/// The column laid out from `top` (physical px, the content box's top margin): the clock's and
/// text's rows and the field box's height, all physical; the gaps at `scale`.
pub fn stack_in(top: u32, clock_row: u32, text_row: u32, field_h: u32, scale: i32) -> Stack {
    let e = scale.max(1) as u32;
    let (g1, g2, g3) = (GAPS.0 * e, GAPS.1 * e, GAPS.2 * e);
    let date_y = top + clock_row + g1;
    let field_y = date_y + text_row + g2;
    let caps_y = field_y + field_h + g3;
    Stack { clock_y: top, date_y, field_y, caps_y, bottom: caps_y + text_row }
}
