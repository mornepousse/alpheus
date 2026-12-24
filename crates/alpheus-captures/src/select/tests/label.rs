//! Tests of the label's place (`label.rs`): under the corner, then above, then inside.

use super::support::*;
use crate::select::label::{LABEL_GAP, label_origin};

#[test]
fn the_label_goes_under_the_corner_then_above_then_inside() {
    let bounds = (1000, 600);
    let label = (80, 24);
    // Room below: under the bottom left corner.
    assert_eq!(label_origin(rect(100, 100, 200, 150), label, bounds), (100, 100 + 150 + LABEL_GAP));
    // No room below: above the top left corner.
    assert_eq!(label_origin(rect(100, 300, 200, 300), label, bounds), (100, 300 - LABEL_GAP - 24));
    // The whole height: inside, near the top left corner.
    assert_eq!(label_origin(rect(100, 0, 200, 600), label, bounds), (100 + LABEL_GAP, LABEL_GAP));
    // Near the right edge: pulled back so it stays on the output.
    assert_eq!(label_origin(rect(950, 100, 50, 50), label, bounds).0, 1000 - 80);
}
