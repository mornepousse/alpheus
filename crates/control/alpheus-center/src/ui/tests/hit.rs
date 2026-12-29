//! Tests of the targets' file (`hit.rs`): the value a click on a slider's bar means.

use crate::ui::hit::slider_pick;
use ratatui::layout::Rect;

#[test]
fn value_of_a_click_on_a_bar() {
    let bar = Rect::new(10, 0, 21, 1);
    assert_eq!(slider_pick(bar, 10), 0);
    assert_eq!(slider_pick(bar, 30), 100);
    assert_eq!(slider_pick(bar, 20), 50);
    assert_eq!(slider_pick(bar, 2), 0, "dragged left of the bar");
    assert_eq!(slider_pick(bar, 70), 100, "dragged right of the bar");
    assert_eq!(slider_pick(Rect::new(0, 0, 1, 1), 0), 0);
}
