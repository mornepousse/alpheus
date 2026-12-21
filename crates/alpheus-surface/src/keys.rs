//! The keys the daemon's keyboard surfaces understand.
//!
//! The launcher's box, the notepad, a tray menu, the calendar and every panel read their keys from
//! here, as xkbcommon already resolved them: a keysym with the layout applied, so Dvorak's letters
//! are Dvorak's, and the text the key produces. `Key` is the closed set of what any of them can
//! answer to, which is why a new key is added here once and not in five places. Pure: no Wayland,
//! and the tests feed keysyms directly.
//!
//! Never:
//! - read a scancode or a raw keycode: the layout the user chose must decide what a key means (the
//!   power menu's row digits alone are read by position, in `power::position_digit`);
//! - decide what a key does: that belongs to each box's own model (`launcher::model`,
//!   `features::notes::keys`, the popups), which is what lets the same key mean different things;
//! - repeat a key that must act once: the caller tells a repeat from a press
//!   (`the_keyboards_own_repeat_is_told_from_a_press`).
//!
//! See: docs/features/launcher.md, docs/features/notes.md and docs/features/quick-settings.md (the
//! keys a reader sees). The control center has its own keymap, with the Dvorak navigation keys of
//! `config.toml` (docs/configuration.md, `[keys]`).

use xkeysym::{Keysym, key};

/// The evdev codes of the top row's 1 and 9: Alt+digit is read by position.
const KEY_1: u32 = 2;
const KEY_9: u32 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Backspace,
    CtrlU,
    CtrlW,
    Up,
    Down,
    PageUp,
    PageDown,
    Home,
    End,
    CtrlN,
    CtrlP,
    Enter,
    /// Shift+Enter: the launcher's symbol rows type; everywhere else it is read as Enter.
    ShiftEnter,
    CtrlEnter,
    /// Ctrl+C: a symbol or file row of the launcher copies; nothing else reads it.
    CtrlC,
    /// Ctrl+Shift+C: a file row copies its name.
    CtrlShiftC,
    /// Ctrl+K: opens the launcher's action list on a file or symbol row.
    CtrlK,
    /// Ctrl+R: the launcher's recent searches.
    CtrlR,
    /// Ctrl+Space: the launcher's preview of a file row.
    CtrlSpace,
    /// Alt+1 to Alt+9 by key position: a user action of a file row. Only the launcher reads it.
    Alt(u8),
    Escape,
    Tab,
    BackTab,
    /// The launcher ignores them (model.rs); a tray menu enters a submenu (→) or goes back a level (←).
    Left,
    Right,
    /// Removes the selected entry in the notifications panel; the launcher ignores it.
    Delete,
}

impl Key {
    /// What a grabbing popup gets: Shift+Enter is Enter, and the keys only the launcher's rows read
    /// (Ctrl+C, Ctrl+Shift+C, Ctrl+K, Ctrl+R, Ctrl+Space, Alt+digit) nothing.
    pub fn for_popup(self) -> Option<Key> {
        match self {
            Key::ShiftEnter => Some(Key::Enter),
            Key::CtrlC | Key::CtrlShiftC | Key::CtrlK | Key::CtrlR | Key::CtrlSpace | Key::Alt(_) => None,
            k => Some(k),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mods {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub logo: bool,
}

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

/// Whether SCTK's compose state may hold a half-typed sequence: a press gave no text while the
/// state waits for more. SCTK answers `None` only for an ignored key (a modifier, skipped here), a
/// sequence in progress or a cancelled one; a key outside any sequence always gives `Some`, even
/// `Some("")` for Left. So no list of dead keys is needed: it also covers a user's `~/.XCompose`. SCTK never resets that state and gives no way to read or reset it, so
/// the launcher's open drops the kept keyboard when this is set (`launcher_keyboard_acquire`): a
/// fresh one starts with an empty state. A cancelled sequence leaves it set until the next text:
/// a needless rebind at worst, never a missed one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Composing(bool);

impl Composing {
    /// A key press: `utf8` is what SCTK's compose state answered (None while it waits for more).
    pub fn pressed(&mut self, sym: Keysym, utf8: Option<&str>) {
        let raw = sym.raw();
        // A modifier is ignored by the compose state: it neither starts nor ends a sequence.
        if matches!(raw, 0xfe01..=0xfe13 | 0xff7e..=0xff7f | 0xffe1..=0xffee) {
            return;
        }
        self.0 = utf8.is_none();
    }

    /// Whether a sequence may be pending, cleared: asked once per open.
    pub fn take(&mut self) -> bool {
        std::mem::take(&mut self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Mods = Mods { ctrl: false, shift: false, alt: false, logo: false };
    const CTRL: Mods = Mods { ctrl: true, ..NONE };
    const SHIFT: Mods = Mods { shift: true, ..NONE };

    fn sym(raw: u32) -> Keysym {
        Keysym::new(raw)
    }

    /// `translate` for a key whose position does not matter.
    fn translate(sym: Keysym, utf8: Option<&str>, mods: Mods) -> Option<Key> {
        super::translate(sym, utf8, mods, 0)
    }

    #[test]
    fn the_new_ctrl_keys() {
        for shifted in [CTRL, Mods { shift: true, ..CTRL }] {
            assert_eq!(translate(Keysym::from_char('k'), Some("\u{b}"), shifted), Some(Key::CtrlK));
            assert_eq!(translate(Keysym::from_char('K'), None, shifted), Some(Key::CtrlK));
            assert_eq!(translate(Keysym::from_char('r'), Some("\u{12}"), shifted), Some(Key::CtrlR));
            assert_eq!(translate(Keysym::from_char('R'), None, shifted), Some(Key::CtrlR));
            assert_eq!(translate(sym(key::space), Some(" "), shifted), Some(Key::CtrlSpace));
        }
        assert_eq!(translate(Keysym::from_char('c'), Some("\u{3}"), CTRL), Some(Key::CtrlC));
        assert_eq!(translate(Keysym::from_char('C'), None, Mods { shift: true, ..CTRL }), Some(Key::CtrlShiftC));
        assert_eq!(
            translate(Keysym::from_char('c'), None, Mods { shift: true, ..CTRL }),
            Some(Key::CtrlShiftC),
            "Shift, not the keysym's case"
        );
        let alt = Mods { alt: true, ..CTRL };
        assert_eq!(translate(Keysym::from_char('k'), None, alt), None, "Ctrl+Alt+k is not Ctrl+k");
        assert_eq!(translate(Keysym::from_char('k'), Some("k"), NONE), Some(Key::Char('k')), "plain k is text");
    }

    #[test]
    fn alt_digits_follow_the_key_position() {
        // SCTK's `raw_code` is the evdev code (KEY_1 = 2 ... KEY_9 = 10), as the notepad's tests pin.
        let alt = Mods { alt: true, ..NONE };
        let at = |s, code, m| super::translate(s, None, m, code);
        assert_eq!(at(sym(key::ampersand), 2, alt), Some(Key::Alt(1)), "AZERTY's & is the 1 key");
        assert_eq!(at(sym(key::_9), 10, alt), Some(Key::Alt(9)));
        assert_eq!(at(sym(key::_0), 11, alt), None, "0 is not a row");
        assert_eq!(at(sym(key::KP_1), 79, alt), None, "the keypad is not a position");
        assert_eq!(at(sym(key::ampersand), 2, Mods { alt: true, ctrl: true, ..NONE }), None);
        assert_eq!(at(sym(key::ampersand), 2, Mods { alt: true, logo: true, ..NONE }), None);
        assert_eq!(at(sym(key::ampersand), 2, NONE), None, "without Alt it types");
    }

    #[test]
    fn navigation_and_editing_keys() {
        let cases = [
            (key::Return, Key::Enter),
            (key::KP_Enter, Key::Enter),
            (key::BackSpace, Key::Backspace),
            (key::Escape, Key::Escape),
            (key::Tab, Key::Tab),
            (key::ISO_Left_Tab, Key::BackTab),
            (key::Up, Key::Up),
            (key::KP_Down, Key::Down),
            (key::Page_Up, Key::PageUp),
            (key::Page_Down, Key::PageDown),
            (key::Home, Key::Home),
            (key::End, Key::End),
            (key::Left, Key::Left),
            (key::Right, Key::Right),
            (key::Delete, Key::Delete),
            (key::KP_Delete, Key::Delete),
        ];
        for (raw, k) in cases {
            assert_eq!(translate(sym(raw), None, NONE), Some(k), "{:?}", sym(raw));
        }
        assert_eq!(translate(sym(key::Tab), None, SHIFT), Some(Key::BackTab), "Shift+Tab");
        assert_eq!(translate(sym(key::Return), Some("\r"), NONE), Some(Key::Enter), "its text \\r is not a character");
    }

    #[test]
    fn ctrl_shortcuts_follow_the_keysym_whatever_the_layout() {
        // Dvorak: xkbcommon already gives the keysym printed on the key (the
        // physical key differs from QWERTY's, the keysym does not), and Ctrl
        // makes the text a control character: only the keysym counts.
        for (c, k) in [('n', Key::CtrlN), ('p', Key::CtrlP), ('u', Key::CtrlU), ('w', Key::CtrlW)] {
            let control = char::from_u32(c as u32 - 0x60).unwrap().to_string();
            assert_eq!(translate(Keysym::from_char(c), Some(&control), CTRL), Some(k), "Ctrl+{c}");
            assert_eq!(translate(Keysym::from_char(c.to_ascii_uppercase()), None, Mods { shift: true, ..CTRL }), Some(k), "Ctrl+Shift+{c}");
        }
        assert_eq!(translate(sym(key::Return), None, CTRL), Some(Key::CtrlEnter));
        assert_eq!(translate(sym(key::KP_Enter), None, CTRL), Some(Key::CtrlEnter));
        assert_eq!(translate(Keysym::from_char('x'), Some("\u{18}"), CTRL), None, "an unbound Ctrl+key does nothing");
        assert_eq!(translate(sym(key::space), Some(" "), CTRL), Some(Key::CtrlSpace), "Ctrl+Space: the preview toggle");
        assert_eq!(translate(sym(key::Down), None, CTRL), Some(Key::Down), "Ctrl does not block navigation");
    }

    #[test]
    fn shift_enter_and_ctrl_c_translate() {
        assert_eq!(translate(sym(key::Return), Some("\r"), SHIFT), Some(Key::ShiftEnter));
        assert_eq!(translate(sym(key::KP_Enter), None, SHIFT), Some(Key::ShiftEnter));
        assert_eq!(
            translate(sym(key::Return), None, Mods { ctrl: true, shift: true, ..NONE }),
            Some(Key::CtrlEnter),
            "Ctrl+Shift+Enter stays Ctrl+Enter"
        );
        assert_eq!(translate(Keysym::from_char('c'), Some("\u{3}"), CTRL), Some(Key::CtrlC));
        assert_eq!(translate(Keysym::from_char('c'), Some("c"), NONE), Some(Key::Char('c')), "plain c is text");
    }

    #[test]
    fn text_becomes_characters_never_control_ones() {
        assert_eq!(translate(Keysym::from_char('a'), Some("a"), NONE), Some(Key::Char('a')));
        assert_eq!(translate(Keysym::from_char('A'), Some("A"), SHIFT), Some(Key::Char('A')), "Shift is text");
        assert_eq!(translate(Keysym::from_char('é'), Some("é"), NONE), Some(Key::Char('é')));
        assert_eq!(translate(Keysym::from_char('>'), Some(">"), SHIFT), Some(Key::Char('>')));
        assert_eq!(translate(sym(key::space), Some(" "), NONE), Some(Key::Char(' ')));
        assert_eq!(translate(sym(0x31), Some("1"), NONE), Some(Key::Char('1')));
        assert_eq!(translate(sym(0xffb1), Some("1"), NONE), Some(Key::Char('1')), "KP_1 with NumLock: its text");
        assert_eq!(translate(sym(0xffff), Some("\u{7f}"), NONE), Some(Key::Delete), "Delete: its text \\x7f is not a character");
        assert_eq!(translate(Keysym::from_char('a'), Some("\u{7f}"), NONE), None, "\\x7f: a control character");
        assert_eq!(translate(Keysym::from_char('a'), Some("\u{1b}"), NONE), None);
        assert_eq!(translate(Keysym::from_char('a'), None, NONE), None, "no text: nothing");
        assert_eq!(translate(Keysym::from_char('a'), Some("ab"), NONE), None, "several characters at once: ignored");
        assert_eq!(translate(sym(0xffe1), None, SHIFT), None, "a modifier alone");
    }

    #[test]
    fn alt_and_logo_never_type() {
        assert_eq!(translate(Keysym::from_char('a'), Some("a"), Mods { alt: true, ..NONE }), None);
        assert_eq!(translate(Keysym::from_char('a'), Some("a"), Mods { logo: true, ..NONE }), None);
        assert_eq!(translate(Keysym::from_char('n'), Some("n"), Mods { ctrl: true, alt: true, ..NONE }), None, "Ctrl+Alt+n is not Ctrl+n");
    }

    #[test]
    fn a_dead_key_without_text_leaves_a_sequence_pending_until_text_comes() {
        let mut c = Composing::default();
        c.pressed(sym(key::dead_acute), None);
        c.pressed(sym(key::Shift_L), None); // a modifier changes nothing
        assert_eq!(c, Composing(true));
        c.pressed(sym(key::e), Some("\u{e9}")); // the sequence completed
        assert!(!c.take());
        c.pressed(sym(key::Multi_key), None);
        c.pressed(sym(key::o), None); // a three-key sequence goes on
        assert!(c.take());
        assert!(!c.take(), "taken once");
    }

    #[test]
    fn plain_keys_never_start_a_sequence() {
        let mut c = Composing::default();
        c.pressed(sym(key::e), Some("e"));
        c.pressed(sym(key::Left), Some("")); // what SCTK sends for a key without text
        c.pressed(sym(key::Shift_L), None);
        assert!(!c.take());
    }

    #[test]
    fn a_dead_key_outside_the_old_range_still_starts_a_sequence() {
        let mut c = Composing::default();
        c.pressed(sym(0xfe90), None); // dead_lowline
        assert!(c.take());
    }
}
