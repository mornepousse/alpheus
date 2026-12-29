//! The span's tests.

use super::support::{named, spans};
use crate::draw::row::fit;
use crate::draw::span::tab_at;

#[test]
fn a_click_hits_the_tab_under_it() {
    let t = named(&["courses", "todo", "new"], 0);
    let s = spans(fit(&t, "courses", 46));
    for (column, want) in [(0, Some(0)), (8, Some(0)), (9, None), (10, None), (11, Some(1)), (24, None)] {
        assert_eq!(tab_at(&s, column), want, "column {column}");
    }
}
