//! Tests of where the lens goes (`lens.rs`).

use crate::pick::lens::{LENS_GAP, lens_origin};

#[test]
fn the_lens_goes_beside_the_pointer_and_stays_on_the_output() {
    let bounds = (1000, 800);
    let block = (100, 130);
    // Room right and below: there, past a gap, so the pointer's pixel stays in view.
    assert_eq!(lens_origin((200, 300), block, bounds), (200 + LENS_GAP, 300 + LENS_GAP));
    // Near the right edge: to the left of the pointer.
    assert_eq!(lens_origin((950, 300), block, bounds), (950 - LENS_GAP - 100, 300 + LENS_GAP));
    // Near the bottom: above it.
    assert_eq!(lens_origin((200, 780), block, bounds), (200 + LENS_GAP, 780 - LENS_GAP - 130));
    // An output smaller than the block: pinned at its top left, never negative.
    assert_eq!(lens_origin((10, 10), block, (50, 50)), (0, 0));
}
