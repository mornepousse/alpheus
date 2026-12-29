//! `KeyTo`, who gets a key, and the key a grabbing popup reads from an event.

use alpheus_surface::keys;
use alpheus_surface::keys::key::Key;
use alpheus_surface::keys::mods::Mods;
use smithay_client_toolkit::seat::keyboard::KeyEvent;

/// Who gets a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeyTo {
    Launcher,
    Notes,
    Popup,
    Nobody,
}

/// The launcher first (it never coexists with a popup, but if it did, typing goes to it), then the
/// quick notepad (never open with the launcher either), then a grabbing popup; a tooltip never
/// takes keys.
pub(crate) fn key_to(launcher_open: bool, notes_open: bool, grabbing_popup: bool) -> KeyTo {
    if launcher_open {
        KeyTo::Launcher
    } else if notes_open {
        KeyTo::Notes
    } else if grabbing_popup {
        KeyTo::Popup
    } else {
        KeyTo::Nobody
    }
}

/// The key a grabbing popup gets for `event`: the typed one (`keys::translate::translate`), except that in the
/// power menu (`power`) a top-row key that types no character, or one that is not an ASCII letter or
/// digit, is read by its position (`power::position_digit`), so AZERTY's `&` is 1 without Shift. A
/// named key (an arrow, Enter, Escape) keeps its meaning and a typed ASCII letter or digit is that
/// character, whatever code it came on: a virtual keyboard (wtype, squeekboard) numbers its keys as
/// it likes, and a letter read as a row could run Log out at once. Top rows type punctuation or
/// accented letters (AZERTY, Bépo, Czech, programmer Dvorak), so "A digit picks a power row" (docs/decisions.md) holds.
pub(crate) fn popup_key_of(event: &KeyEvent, mods: Mods, power: bool) -> Option<Key> {
    let typed = keys::translate::translate(event.keysym, event.utf8.as_deref(), mods, event.raw_code).and_then(Key::for_popup);
    let by_position = power
        && match typed {
            None => true,
            Some(Key::Char(c)) => !c.is_ascii_alphanumeric(),
            Some(_) => false,
        };
    if by_position && let Some(digit) = alpheus_popups::power::position_digit(event.raw_code, mods) {
        return Some(digit);
    }
    typed
}
