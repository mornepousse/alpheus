//! Tests of the picture's grid and of the module's size.

use super::*;

#[test]
fn module_px_is_an_integer_floor_with_a_floor_of_three() {
    assert_eq!(module_px(400, 41), 8, "400 / 49 = 8.16 floors to 8");
    assert_eq!(module_px(100, 41), 3, "never under three");
    assert_eq!(module_px(49 * 5 - 1, 41), 4, "one px short of 5 is 4, not rounded up");
}

#[test]
fn a_picture_holds_exactly_size_squared_modules() {
    assert!(Picture::new(2, [true, false, false].into_iter()).is_none());
    assert!(Picture::new(2, [true; 5].into_iter()).is_none());
    let p = Picture::new(2, [true, false, false, true].into_iter()).expect("four modules");
    assert_eq!(p.size(), 2);
    assert!(p.dark(0, 0) && p.dark(1, 1) && !p.dark(1, 0) && !p.dark(0, 1));
    assert!(!p.dark(2, 0) && !p.dark(0, 2), "light outside the grid");
}

#[test]
fn wipe_zeroes_every_module() {
    let mut p = Picture::new(3, std::iter::repeat_n(true, 9)).unwrap();
    p.wipe();
    assert!(p.dark.iter().all(|&b| b == 0));
}

#[test]
fn dropping_a_picture_wipes_it() {
    // The buffer is freed by the drop glue, so it cannot be read afterwards: the drop is pinned in
    // the source, where `Drop::drop` must call `wipe`.
    let src = include_str!("../picture.rs");
    let body = src.split("impl Drop for Picture").nth(1).and_then(|t| t.split("\n}\n").next()).expect("the Drop impl");
    assert!(body.contains("self.wipe()"), "Drop wipes the modules: {body}");
}
