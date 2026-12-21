//! Tests of the keys: keysyms in, `Key` out.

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
