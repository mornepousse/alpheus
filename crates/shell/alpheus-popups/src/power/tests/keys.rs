//! Tests of the top row read by position.

use crate::power::keys::position_digit;
use alpheus_surface::keys::key::Key;
use alpheus_surface::keys::mods::Mods;

/// The top row by position: evdev 2 to 10 are 1 to 9 whatever the layout types (AZERTY's `&`,
/// Shift or not); 11 (`0`), 1 (Escape), the keypad's codes and a held Ctrl, Alt or Super are not.
#[test]
fn the_top_rows_keys_are_digits_by_position() {
    let none = Mods::default();
    for code in 2..=10u32 {
        assert_eq!(position_digit(code, none), char::from_digit(code - 1, 10).map(Key::Char), "code {code}");
    }
    let shift = Mods { shift: true, ..none };
    assert_eq!(position_digit(2, shift), Some(Key::Char('1')), "Shift does not matter");
    for code in [0, 1, 11, 12, 16, 79, 80, 81] {
        assert_eq!(position_digit(code, none), None, "code {code}");
    }
    for mods in [Mods { ctrl: true, ..none }, Mods { alt: true, ..none }, Mods { logo: true, ..none }] {
        assert_eq!(position_digit(2, mods), None, "{mods:?}");
    }
}
