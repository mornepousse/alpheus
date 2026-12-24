//! A keysym, its text and its modifiers turned into a `Key`.

use crate::keys::key::{KEY_1, KEY_9, Key};
use crate::keys::mods::Mods;
use xkeysym::{Keysym, key};

/// xkb keysym (already layout-resolved by xkbcommon) + its text → Key.
/// Ctrl+n/p/u/w/k/r/Space/c/Enter and Shift+Enter by keysym (Ctrl+Shift+c is its own key);
/// Alt+1 to Alt+9 by `code`, the key's evdev code (as the notepad's tabs: AZERTY's `&` is 1); Shift+Tab or ISO_Left_Tab → BackTab;
/// KP_Enter = Enter; printable text without Ctrl/Alt/Logo → Char (control
/// characters never); anything else → None.
///
/// The Ctrl shortcuts match the *Latin* keysyms (`key::n`/`key::N`, …) deliberately, the same
/// way the Dvorak case below does: Ctrl+letter is conventionally bound to the Latin letter's
/// keysym on Linux regardless of the active layout (xkbcommon's own "Ctrl falls back to the
/// ASCII keysym" behaviour). A layout that does not follow this convention would miss these
/// shortcuts; nothing here can detect that without more context than a pure function has.
pub fn translate(sym: Keysym, utf8: Option<&str>, mods: Mods, code: u32) -> Option<Key> {
    let raw = sym.raw();
    if mods.alt
        && !mods.ctrl
        && !mods.logo
        && (KEY_1..=KEY_9).contains(&code)
        && let Ok(n) = u8::try_from(code - KEY_1 + 1)
    {
        return Some(Key::Alt(n));
    }
    if mods.ctrl && !mods.alt && !mods.logo {
        let k = match raw {
            key::n | key::N => Some(Key::CtrlN),
            key::p | key::P => Some(Key::CtrlP),
            key::u | key::U => Some(Key::CtrlU),
            key::w | key::W => Some(Key::CtrlW),
            key::c | key::C if mods.shift => Some(Key::CtrlShiftC),
            key::c | key::C => Some(Key::CtrlC),
            key::k | key::K => Some(Key::CtrlK),
            key::r | key::R => Some(Key::CtrlR),
            key::space => Some(Key::CtrlSpace),
            key::Return | key::KP_Enter => Some(Key::CtrlEnter),
            _ => None,
        };
        if k.is_some() {
            return k;
        }
    }
    let k = match raw {
        key::Return | key::KP_Enter if mods.shift => Some(Key::ShiftEnter),
        key::Return | key::KP_Enter => Some(Key::Enter),
        key::BackSpace => Some(Key::Backspace),
        key::Escape => Some(Key::Escape),
        key::ISO_Left_Tab => Some(Key::BackTab),
        key::Tab if mods.shift => Some(Key::BackTab),
        key::Tab => Some(Key::Tab),
        key::Up | key::KP_Up => Some(Key::Up),
        key::Down | key::KP_Down => Some(Key::Down),
        key::Page_Up | key::KP_Page_Up => Some(Key::PageUp),
        key::Page_Down | key::KP_Page_Down => Some(Key::PageDown),
        key::Home | key::KP_Home => Some(Key::Home),
        key::End | key::KP_End => Some(Key::End),
        key::Left | key::KP_Left => Some(Key::Left),
        key::Right | key::KP_Right => Some(Key::Right),
        key::Delete | key::KP_Delete => Some(Key::Delete),
        _ => None,
    };
    if k.is_some() {
        return k;
    }
    if mods.ctrl || mods.alt || mods.logo {
        return None;
    }
    let mut chars = utf8?.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if !c.is_control() => Some(Key::Char(c)),
        _ => None,
    }
}
