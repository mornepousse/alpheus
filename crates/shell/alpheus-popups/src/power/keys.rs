//! The digit a top-row key stands for by its position.

use alpheus_surface::keys::key::{KEY_1, KEY_9, Key};
use alpheus_surface::keys::mods::Mods;

/// The digit a top-row key stands for by its position (evdev `KEY_1` to `KEY_9`, the event's
/// `raw_code`), whatever character the layout types there, so AZERTY's `&` key is 1 without Shift.
/// None for any other key, and with Ctrl, Alt or Super held (as on the typed path, which reads no
/// character then); Shift does not matter. The keypad keeps the typed path (its digits with
/// NumLock). Only the power menu reads keys this way. See docs/decisions.md, "A digit picks a power
/// row, and the same digit confirms".
pub fn position_digit(raw_code: u32, mods: Mods) -> Option<Key> {
    if mods.ctrl || mods.alt || mods.logo || !(KEY_1..=KEY_9).contains(&raw_code) {
        return None;
    }
    // `from_digit` gives Some for 1 to 9 (`raw_code - 1`), which the range above ensures.
    char::from_digit(raw_code - 1, 10).map(Key::Char)
}
