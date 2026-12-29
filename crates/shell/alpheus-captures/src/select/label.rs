//! Where the label of a selection goes.
//!
//! Never: put it outside the output as far as its size allows; log, or panic.
//! See: docs/features/captures.md

use crate::pixels::rect::Rect;

/// Logical px between the selection and its label.
pub const LABEL_GAP: i32 = 6;

/// Where the label's top left goes: under the rectangle's bottom left corner; above its top left
/// when that would leave the output at the bottom; inside it when neither fits. Always kept
/// within the output as far as the label's own size allows.
pub fn label_origin(rect: Rect, label: (u32, u32), bounds: (u32, u32)) -> (i32, i32) {
    let (lw, lh) = (label.0 as i32, label.1 as i32);
    let (bw, bh) = (bounds.0 as i32, bounds.1 as i32);
    let x_for = |x: i32| x.min(bw - lw).max(0);
    let below = rect.y + rect.height as i32 + LABEL_GAP;
    if below + lh <= bh {
        return (x_for(rect.x), below);
    }
    let above = rect.y - LABEL_GAP - lh;
    if above >= 0 {
        return (x_for(rect.x), above);
    }
    (x_for(rect.x + LABEL_GAP), (rect.y + LABEL_GAP).min(bh - lh).max(0))
}
