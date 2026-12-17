//! The keys the pad understands, from what xkbcommon already resolved; the held-key repeat is the caller's.
//!
//! Never: panic, or log.
//! See: docs/features/notes.md

use crate::features::power::{KEY_1, KEY_9};
use crate::keys::Mods;
use xkeysym::{Keysym, key};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Motion {
    Left,
    Right,
    WordLeft,
    WordRight,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    DocStart,
    DocEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NoteKey {
    Char(char),
    Enter,
    Tab,
    Tick,
    Backspace,
    Delete,
    WordBackspace,
    WordDelete,
    Move {
        to: Motion,
        extend: bool,
    },
    SelectAll,
    Copy,
    Cut,
    Paste,
    Escape,
    NewTab,
    CloseTab,
    ReopenTab,
    NextTab,
    PrevTab,
    /// Alt+digit: the 1-based position.
    Jump(u8),
}

/// keysym + text → pad key. Ctrl+a/c/x/v by the Latin keysym (as `keys::translate` does for the
/// launcher: Ctrl+letter follows the Latin letter whatever the layout); Ctrl+←/→ word moves,
/// Ctrl+Home/End the whole text, Ctrl+Backspace/Delete word deletes; Shift on a move extends the
/// selection; keypad keys like their main keys; Return and KP_Enter are Enter, Shift or not, and Tick with Ctrl;
/// printable text without Ctrl, Alt or Logo is a character; anything else `None`. Tabs: Ctrl+t new,
/// Ctrl+Shift+t reopen, Ctrl+w (Shift or not) close, Ctrl+Tab / Ctrl+PageDown next, Ctrl+Shift+Tab /
/// Ctrl+PageUp previous, Alt+digit by key position (`raw_code`) so AZERTY's `&` key is 1; AltGr
/// (`alt` unset) still types.
pub(super) fn translate(sym: Keysym, utf8: Option<&str>, mods: Mods, raw_code: u32) -> Option<NoteKey> {
    if let Some(n) = alt_digit(raw_code, mods) {
        return Some(NoteKey::Jump(n));
    }
    if mods.alt || mods.logo {
        return None;
    }
    let raw = sym.raw();
    let extend = mods.shift;
    let mv = |to| Some(NoteKey::Move { to, extend });
    if mods.ctrl {
        return match raw {
            // Shift alone tells new from reopen: Caps Lock gives the capital keysym without it.
            key::t | key::T => Some(if mods.shift { NoteKey::ReopenTab } else { NoteKey::NewTab }),
            key::w | key::W => Some(NoteKey::CloseTab),
            key::Tab | key::ISO_Left_Tab | key::Page_Down | key::KP_Page_Down | key::Page_Up | key::KP_Page_Up => {
                let back = matches!(raw, key::ISO_Left_Tab | key::Page_Up | key::KP_Page_Up) || (raw == key::Tab && mods.shift);
                Some(if back { NoteKey::PrevTab } else { NoteKey::NextTab })
            }
            key::a | key::A => Some(NoteKey::SelectAll),
            key::c | key::C => Some(NoteKey::Copy),
            key::x | key::X => Some(NoteKey::Cut),
            key::v | key::V => Some(NoteKey::Paste),
            key::Left | key::KP_Left => mv(Motion::WordLeft),
            key::Right | key::KP_Right => mv(Motion::WordRight),
            key::Home | key::KP_Home => mv(Motion::DocStart),
            key::End | key::KP_End => mv(Motion::DocEnd),
            key::Return | key::KP_Enter => Some(NoteKey::Tick),
            key::BackSpace => Some(NoteKey::WordBackspace),
            key::Delete | key::KP_Delete => Some(NoteKey::WordDelete),
            _ => None,
        };
    }
    match raw {
        key::Return | key::KP_Enter => Some(NoteKey::Enter),
        key::Tab if !mods.shift => Some(NoteKey::Tab),
        key::BackSpace => Some(NoteKey::Backspace),
        key::Delete | key::KP_Delete => Some(NoteKey::Delete),
        key::Escape => Some(NoteKey::Escape),
        key::Left | key::KP_Left => mv(Motion::Left),
        key::Right | key::KP_Right => mv(Motion::Right),
        key::Up | key::KP_Up => mv(Motion::Up),
        key::Down | key::KP_Down => mv(Motion::Down),
        key::Home | key::KP_Home => mv(Motion::Home),
        key::End | key::KP_End => mv(Motion::End),
        key::Page_Up | key::KP_Page_Up => mv(Motion::PageUp),
        key::Page_Down | key::KP_Page_Down => mv(Motion::PageDown),
        _ => {
            let mut chars = utf8?.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) if !c.is_control() => Some(NoteKey::Char(c)),
                _ => None,
            }
        }
    }
}

/// The digit an Alt+top-row key stands for by position (as `power::position_digit`, with Alt
/// required): Ctrl or Logo refuse, Shift does not matter, the keypad is not a position.
fn alt_digit(raw_code: u32, mods: Mods) -> Option<u8> {
    if !mods.alt || mods.ctrl || mods.logo || !(KEY_1..=KEY_9).contains(&raw_code) {
        return None;
    }
    u8::try_from(raw_code - KEY_1 + 1).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Mods = Mods { ctrl: false, shift: false, alt: false, logo: false };
    const CTRL: Mods = Mods { ctrl: true, ..NONE };
    const SHIFT: Mods = Mods { shift: true, ..NONE };
    const CTRL_SHIFT: Mods = Mods { ctrl: true, shift: true, ..NONE };
    const ALT: Mods = Mods { alt: true, ..NONE };

    fn sym(raw: u32) -> Keysym {
        Keysym::new(raw)
    }

    #[test]
    fn ctrl_enter_is_tick() {
        assert_eq!(translate(sym(key::Return), None, CTRL, 0), Some(NoteKey::Tick));
        assert_eq!(translate(sym(key::KP_Enter), None, CTRL, 0), Some(NoteKey::Tick));
        assert_eq!(translate(sym(key::Return), None, CTRL_SHIFT, 0), Some(NoteKey::Tick));
    }

    #[test]
    fn ctrl_shortcuts_by_latin_keysym() {
        assert_eq!(translate(Keysym::from_char('a'), Some("\u{1}"), CTRL, 0), Some(NoteKey::SelectAll));
        assert_eq!(translate(Keysym::from_char('C'), None, CTRL_SHIFT, 0), Some(NoteKey::Copy));
        assert_eq!(translate(Keysym::from_char('x'), None, CTRL, 0), Some(NoteKey::Cut));
        assert_eq!(translate(Keysym::from_char('v'), None, CTRL, 0), Some(NoteKey::Paste));
        assert_eq!(translate(Keysym::from_char('z'), Some("\u{1a}"), CTRL, 0), None);
    }

    #[test]
    fn moves_extend_with_shift() {
        assert_eq!(translate(sym(key::Left), None, SHIFT, 0), Some(NoteKey::Move { to: Motion::Left, extend: true }));
        assert_eq!(translate(sym(key::Right), None, CTRL_SHIFT, 0), Some(NoteKey::Move { to: Motion::WordRight, extend: true }));
        assert_eq!(translate(sym(key::End), None, CTRL, 0), Some(NoteKey::Move { to: Motion::DocEnd, extend: false }));
        assert_eq!(translate(sym(key::KP_Up), None, NONE, 0), Some(NoteKey::Move { to: Motion::Up, extend: false }));
        assert_eq!(translate(sym(key::Page_Down), None, SHIFT, 0), Some(NoteKey::Move { to: Motion::PageDown, extend: true }));
        assert_eq!(translate(sym(key::Home), None, NONE, 0), Some(NoteKey::Move { to: Motion::Home, extend: false }));
    }

    #[test]
    fn text_and_edits() {
        assert_eq!(translate(Keysym::from_char('é'), Some("é"), NONE, 0), Some(NoteKey::Char('é')));
        assert_eq!(translate(Keysym::from_char('A'), Some("A"), SHIFT, 0), Some(NoteKey::Char('A')));
        assert_eq!(translate(sym(key::Return), Some("\r"), NONE, 0), Some(NoteKey::Enter));
        assert_eq!(translate(sym(key::Return), None, SHIFT, 0), Some(NoteKey::Enter));
        assert_eq!(translate(sym(key::KP_Enter), None, NONE, 0), Some(NoteKey::Enter));
        assert_eq!(translate(sym(key::Tab), Some("\t"), NONE, 0), Some(NoteKey::Tab));
        assert_eq!(translate(sym(key::BackSpace), None, NONE, 0), Some(NoteKey::Backspace));
        assert_eq!(translate(sym(key::BackSpace), None, CTRL, 0), Some(NoteKey::WordBackspace));
        assert_eq!(translate(sym(key::Delete), None, NONE, 0), Some(NoteKey::Delete));
        assert_eq!(translate(sym(key::Delete), None, CTRL, 0), Some(NoteKey::WordDelete));
        assert_eq!(translate(sym(key::Escape), None, NONE, 0), Some(NoteKey::Escape));
        assert_eq!(translate(Keysym::from_char('a'), Some("a"), ALT, 0), None);
        assert_eq!(translate(Keysym::from_char('a'), Some("a"), Mods { logo: true, ..NONE }, 0), None);
        assert_eq!(translate(sym(key::F5), None, NONE, 0), None);
    }

    #[test]
    fn ctrl_t_w_by_latin_keysym() {
        assert_eq!(translate(Keysym::from_char('t'), None, CTRL, 0), Some(NoteKey::NewTab));
        assert_eq!(translate(Keysym::from_char('T'), None, CTRL_SHIFT, 0), Some(NoteKey::ReopenTab));
        assert_eq!(translate(Keysym::from_char('t'), None, CTRL_SHIFT, 0), Some(NoteKey::ReopenTab));
        assert_eq!(translate(Keysym::from_char('w'), None, CTRL, 0), Some(NoteKey::CloseTab));
        // Caps Lock: the keysym is the capital, Shift is not held.
        assert_eq!(translate(Keysym::from_char('T'), None, CTRL, 0), Some(NoteKey::NewTab));
        assert_eq!(translate(Keysym::from_char('W'), None, CTRL_SHIFT, 0), Some(NoteKey::CloseTab));
    }

    #[test]
    fn ctrl_tab_and_its_reverse() {
        assert_eq!(translate(sym(key::Tab), None, CTRL, 0), Some(NoteKey::NextTab));
        assert_eq!(translate(sym(key::ISO_Left_Tab), None, CTRL_SHIFT, 0), Some(NoteKey::PrevTab));
        assert_eq!(translate(sym(key::Tab), None, CTRL_SHIFT, 0), Some(NoteKey::PrevTab));
    }

    #[test]
    fn ctrl_page_keys_move_between_tabs() {
        assert_eq!(translate(sym(key::Page_Down), None, CTRL, 0), Some(NoteKey::NextTab));
        assert_eq!(translate(sym(key::KP_Page_Down), None, CTRL, 0), Some(NoteKey::NextTab));
        assert_eq!(translate(sym(key::Page_Up), None, CTRL, 0), Some(NoteKey::PrevTab));
        assert_eq!(translate(sym(key::KP_Page_Up), None, CTRL, 0), Some(NoteKey::PrevTab));
        assert_eq!(translate(sym(key::Page_Down), None, NONE, 0), Some(NoteKey::Move { to: Motion::PageDown, extend: false }));
    }

    #[test]
    fn alt_digit_by_position() {
        assert_eq!(translate(sym(key::ampersand), Some("&"), ALT, 2), Some(NoteKey::Jump(1)));
        assert_eq!(translate(sym(key::eacute), Some("é"), ALT, 3), Some(NoteKey::Jump(2)));
        assert_eq!(translate(sym(key::_9), Some("9"), ALT, 10), Some(NoteKey::Jump(9)));
        assert_eq!(translate(sym(key::_0), Some("0"), ALT, 11), None);
        let alt_shift = Mods { alt: true, shift: true, ..NONE };
        assert_eq!(translate(sym(key::_3), Some("3"), alt_shift, 4), Some(NoteKey::Jump(3)));
        let alt_ctrl = Mods { alt: true, ctrl: true, ..NONE };
        assert_eq!(translate(sym(key::ampersand), None, alt_ctrl, 2), None);
        let alt_logo = Mods { alt: true, logo: true, ..NONE };
        assert_eq!(translate(sym(key::ampersand), None, alt_logo, 2), None);
        assert_eq!(translate(sym(key::KP_1), Some("1"), ALT, 79), None);
    }

    #[test]
    fn altgr_still_types() {
        assert_eq!(translate(sym(key::at), Some("@"), NONE, 11), Some(NoteKey::Char('@')));
        assert_eq!(translate(sym(key::numbersign), Some("#"), NONE, 4), Some(NoteKey::Char('#')));
    }

    #[test]
    fn bare_tab_is_still_four_spaces() {
        assert_eq!(translate(sym(key::Tab), Some("\t"), NONE, 0), Some(NoteKey::Tab));
        assert_eq!(translate(sym(key::ISO_Left_Tab), None, SHIFT, 0), None);
    }
}
