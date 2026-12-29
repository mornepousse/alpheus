//! Tests of the regions (`hit_map.rs`): which one a point falls in.

use crate::ui::hit::Target;
use crate::ui::hit_map::HitMap;
use ratatui::layout::Rect;

#[test]
fn the_most_recent_region_wins() {
    let mut h = HitMap::default();
    h.push(Rect::new(0, 2, 80, 1), Target::Item(0));
    h.push(Rect::new(23, 2, 24, 1), Target::Slider { item: 0 });
    h.push(Rect::new(0, 0, 0, 1), Target::Overlay); // empty: ignored
    assert_eq!(h.at(30, 2).map(|x| x.1), Some(Target::Slider { item: 0 }));
    assert_eq!(h.at(5, 2).map(|x| x.1), Some(Target::Item(0)));
    assert_eq!(h.at(5, 3), None);
    assert_eq!(h.at(80, 2), None, "right edge excluded");
}
