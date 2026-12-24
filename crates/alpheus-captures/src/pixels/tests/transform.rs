//! Tests of the output's turns and mirrors (`transform.rs`): an area and a pixel mapped to the buffer.

use crate::pixels::rect::Rect;
use crate::pixels::transform::{Transform, buffer_pixel, map_area};

#[test]
fn a_scaled_or_rotated_output_maps_the_area() {
    let area = Rect { x: 10, y: 20, width: 30, height: 40 };
    // Scale 2, no transform: everything doubles.
    assert_eq!(map_area(area, 2.0, Transform::Normal, (100, 200)), Rect { x: 20, y: 40, width: 60, height: 80 });
    // 90 degrees on a 100 by 200 logical output (buffer 200 by 100): x = 200 - (y + h), y = x.
    assert_eq!(map_area(area, 1.0, Transform::_90, (100, 200)), Rect { x: 140, y: 10, width: 40, height: 30 });
    // Both at once.
    assert_eq!(map_area(area, 2.0, Transform::_90, (100, 200)), Rect { x: 280, y: 20, width: 80, height: 60 });
    // 180 degrees: the area mirrors through the centre.
    assert_eq!(map_area(area, 1.0, Transform::_180, (100, 200)), Rect { x: 60, y: 140, width: 30, height: 40 });
    // 270 degrees: x = y, y = 100 - (x + w).
    assert_eq!(map_area(area, 1.0, Transform::_270, (100, 200)), Rect { x: 20, y: 60, width: 40, height: 30 });
    // Flipped: mirrored left to right.
    assert_eq!(map_area(area, 1.0, Transform::Flipped, (100, 200)), Rect { x: 60, y: 20, width: 30, height: 40 });
    // A fractional scale rounds the edges, not the size.
    assert_eq!(
        map_area(Rect { x: 1, y: 1, width: 1, height: 1 }, 1.5, Transform::Normal, (10, 10)),
        Rect { x: 2, y: 2, width: 1, height: 1 }
    );
}

#[test]
fn the_whole_output_maps_to_the_whole_buffer_under_every_transform() {
    let whole_logical = Rect { x: 0, y: 0, width: 100, height: 200 };
    for t in [Transform::Normal, Transform::_180, Transform::Flipped, Transform::Flipped180] {
        assert_eq!(map_area(whole_logical, 2.0, t, (100, 200)), Rect { x: 0, y: 0, width: 200, height: 400 }, "{t:?}");
    }
    for t in [Transform::_90, Transform::_270, Transform::Flipped90, Transform::Flipped270] {
        assert_eq!(map_area(whole_logical, 2.0, t, (100, 200)), Rect { x: 0, y: 0, width: 400, height: 200 }, "{t:?}");
    }
}

/// `buffer_pixel` is `map_area` for one pixel at scale 1: the picker reads the very pixel an area
/// of 1 × 1 would cut, under every transform.
#[test]
fn one_pixel_maps_as_map_area_maps_it_under_every_transform() {
    let all = [
        Transform::Normal,
        Transform::_90,
        Transform::_180,
        Transform::_270,
        Transform::Flipped,
        Transform::Flipped90,
        Transform::Flipped180,
        Transform::Flipped270,
    ];
    for t in all {
        for (x, y) in [(0, 0), (3, 1), (9, 19), (5, 7)] {
            let r = map_area(Rect { x, y, width: 1, height: 1 }, 1.0, t, (10, 20));
            let got = buffer_pixel(t, (i64::from(x), i64::from(y)), (10, 20));
            assert_eq!(got, (i64::from(r.x), i64::from(r.y)), "{t:?} ({x}, {y})");
        }
    }
}
