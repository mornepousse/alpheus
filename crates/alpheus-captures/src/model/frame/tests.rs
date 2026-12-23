//! The frame maths' tests: formats, crop through the stride, rotation and scale.
use super::*;

fn frame(format: Format, width: u32, height: u32, stride: u32, y_invert: bool, data: Vec<u8>) -> Frame {
    Frame { width, height, stride, format, y_invert, data }
}

fn whole(f: &Frame) -> Rect {
    Rect { x: 0, y: 0, width: f.width, height: f.height }
}

#[test]
fn xrgb_and_argb_become_rgba() {
    // Bytes in memory are B, G, R, X for the little-endian XRGB word.
    let xrgb = frame(Format::Xrgb8888, 2, 1, 8, false, vec![10, 20, 30, 0, 1, 2, 3, 77]);
    assert_eq!(to_rgba(&xrgb, whole(&xrgb)), [30, 20, 10, 255, 3, 2, 1, 255]);
    let argb = frame(Format::Argb8888, 2, 1, 8, false, vec![10, 20, 30, 128, 1, 2, 3, 4]);
    assert_eq!(to_rgba(&argb, whole(&argb)), [30, 20, 10, 128, 3, 2, 1, 4]);
    let xbgr = frame(Format::Xbgr8888, 1, 1, 4, false, vec![10, 20, 30, 0]);
    assert_eq!(to_rgba(&xbgr, whole(&xbgr)), [10, 20, 30, 255]);
    let abgr = frame(Format::Abgr8888, 1, 1, 4, false, vec![10, 20, 30, 40]);
    assert_eq!(to_rgba(&abgr, whole(&abgr)), [10, 20, 30, 40]);
}

#[test]
fn y_invert_flips_rows() {
    // Two rows, the first stored one is the bottom row of the image.
    let data = vec![1, 1, 1, 0, 2, 2, 2, 0];
    let upright = frame(Format::Xbgr8888, 1, 2, 4, false, data.clone());
    assert_eq!(to_rgba(&upright, whole(&upright)), [1, 1, 1, 255, 2, 2, 2, 255]);
    let inverted = frame(Format::Xbgr8888, 1, 2, 4, true, data);
    assert_eq!(to_rgba(&inverted, whole(&inverted)), [2, 2, 2, 255, 1, 1, 1, 255]);
    // A crop of the top row of the image is the last stored row.
    assert_eq!(to_rgba(&inverted, Rect { x: 0, y: 0, width: 1, height: 1 }), [2, 2, 2, 255]);
}

#[test]
fn an_area_crops_through_the_stride_and_is_cut_at_the_frame() {
    // 3 by 2, stride 16 (4 padding bytes a row); pixel value = its index.
    let mut data = vec![0xEE; 32];
    for (i, p) in [(0, 0), (1, 1), (2, 2), (4, 3), (5, 4), (6, 5)].iter().map(|&(i, v)| (i, v as u8)) {
        data[i * 4..i * 4 + 3].copy_from_slice(&[p, p, p]);
    }
    let f = frame(Format::Xbgr8888, 3, 2, 16, false, data);
    assert_eq!(to_rgba(&f, Rect { x: 1, y: 1, width: 2, height: 1 }), [4, 4, 4, 255, 5, 5, 5, 255]);
    // Past the right and bottom edges, and with a negative origin: cut to what is inside.
    assert_eq!(to_rgba(&f, Rect { x: 2, y: 1, width: 9, height: 9 }), [5, 5, 5, 255]);
    assert_eq!(to_rgba(&f, Rect { x: -5, y: 0, width: 6, height: 1 }), [0, 0, 0, 255]);
    assert!(to_rgba(&f, Rect { x: 9, y: 9, width: 2, height: 2 }).is_empty());
}

#[test]
fn a_short_buffer_does_not_panic() {
    let f = frame(Format::Xrgb8888, 2, 2, 8, false, vec![0; 4]);
    assert_eq!(to_rgba(&f, whole(&f)).len(), 16);
}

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

#[test]
fn the_scale_is_read_off_the_frame_so_a_fractional_scale_maps_exactly() {
    let area = Rect { x: 10, y: 20, width: 30, height: 40 };
    // 150 by 90 pixels under a 100 by 60 logical output: scale 1.5 (the integer scale says 2).
    let got = buffer_area((150, 90), area, Some((100, 60)), 2, Transform::Normal);
    assert_eq!(got, Rect { x: 15, y: 30, width: 45, height: 60 });
    // A rotated output: the frame is 400 by 200 (native), shown 100 by 200 logical at scale 2.
    let got = buffer_area((400, 200), area, Some((100, 200)), 2, Transform::_90);
    assert_eq!(got, map_area(area, 2.0, Transform::_90, (100, 200)));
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

#[test]
fn one_pixel_is_read_through_the_stride_the_format_and_the_flip() {
    // 2 by 2, stride 12 (4 padding bytes a row), XRGB: bytes B, G, R, X.
    let data = vec![1, 2, 3, 0, 4, 5, 6, 0, 0xEE, 0xEE, 0xEE, 0xEE, 7, 8, 9, 0, 10, 11, 12, 0, 0xEE, 0xEE, 0xEE, 0xEE];
    let f = frame(Format::Xrgb8888, 2, 2, 12, false, data.clone());
    assert_eq!(pixel(&f, 1, 0), Some([6, 5, 4, 255]));
    assert_eq!(pixel(&f, 0, 1), Some([9, 8, 7, 255]));
    assert_eq!(pixel(&f, 2, 0), None, "past the right edge");
    assert_eq!(pixel(&f, 0, -1), None, "above the top");
    let flipped = frame(Format::Xrgb8888, 2, 2, 12, true, data);
    assert_eq!(pixel(&flipped, 0, 0), Some([9, 8, 7, 255]), "the top row is the last stored");
    let short = frame(Format::Xrgb8888, 2, 2, 12, false, vec![0; 4]);
    assert_eq!(pixel(&short, 1, 1), None, "a short buffer gives nothing, never a panic");
}

/// Without the output's logical size (no xdg-output) the output's own scale factor stands in,
/// and the logical size is the frame's over it (turned a quarter for a rotated output).
#[test]
fn without_a_logical_size_the_output_scale_factor_stands_in() {
    let area = Rect { x: 10, y: 20, width: 30, height: 40 };
    assert_eq!(buffer_area((200, 100), area, None, 2, Transform::Normal), Rect { x: 20, y: 40, width: 60, height: 80 });
    assert_eq!(buffer_area((400, 200), area, None, 2, Transform::_90), map_area(area, 2.0, Transform::_90, (100, 200)));
    assert_eq!(buffer_area((200, 100), area, None, 0, Transform::Normal), area, "a scale of zero is read as 1");
}
