//! The checkbox's tests.

use crate::text::box_at::{BoxAt, box_of};
use crate::text::marks::{Mark, mark_of};

#[test]
fn the_box_sits_after_the_indent() {
    assert_eq!(box_of("  [x] 日本"), Some(BoxAt { start: 2, ticked: true }));
    assert_eq!(box_of("[ ] é"), Some(BoxAt { start: 0, ticked: false }));
    assert_eq!(mark_of("  [x] 日本"), Mark::Done);
    assert_eq!(mark_of("[ ] é"), Mark::Plain);
    assert_eq!(box_of("[ ]"), None);
    assert_eq!(box_of("a [ ] b"), None);
    assert_eq!(box_of("[y] b"), None);
}
