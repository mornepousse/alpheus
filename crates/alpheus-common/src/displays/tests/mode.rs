//! Tests of `Mode`: what is read and how it is written.

use crate::displays::mode::Mode;
use crate::displays::testing::*;

#[test]
fn modes() {
    assert_eq!(Mode::parse("1920x1080@60"), Some(mode(1920, 1080, 60)));
    assert_eq!(Mode::parse(" 2560x1600@60\n"), Some(mode(2560, 1600, 60)));
    assert_eq!(Mode::parse("0x0@0"), None, "disabled output");
    assert_eq!(Mode::parse("1280x720@0"), Some(mode(1280, 720, 0)), "a refresh the compositor does not know");
    assert_eq!(Mode::parse("1920x1080"), None);
    assert_eq!(Mode::parse("1920x1080@59.93"), None, "already rounded to the hertz");
    assert_eq!(mode(1920, 1080, 60).to_string(), "1920x1080@60");
    assert_eq!(mode(1920, 1080, 60).label(), "1920×1080@60");
    assert_eq!(mode(1280, 720, 0).to_string(), "1280x720@0", "the wire keeps the unknown refresh");
    assert_eq!(mode(1280, 720, 0).label(), "1280×720", "shown without a rate");
}
