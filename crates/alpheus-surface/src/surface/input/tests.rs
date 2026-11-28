use super::*;
use alpheus_center::app::action::Action;
use alpheus_center::app::keymap::{Chord, Keymap};
use ratatui::crossterm::event::{KeyCode, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind};
use xkeysym::key;

const NONE: Mods = Mods { ctrl: false, alt: false, shift: false };

fn sym(raw: u32) -> Keysym {
    Keysym::new(raw)
}

fn code(raw: u32, utf8: Option<&str>, mods: Mods) -> Option<KeyCode> {
    key_event(sym(raw), utf8, mods).map(|e| e.code)
}

#[test]
fn the_navigation_keys_map_to_crossterm_codes() {
    let table = [
        (key::Return, KeyCode::Enter),
        (key::KP_Enter, KeyCode::Enter),
        (key::Escape, KeyCode::Esc),
        (key::Tab, KeyCode::Tab),
        (key::ISO_Left_Tab, KeyCode::BackTab),
        (key::BackSpace, KeyCode::Backspace),
        (key::Delete, KeyCode::Delete),
        (key::Insert, KeyCode::Insert),
        (key::Home, KeyCode::Home),
        (key::End, KeyCode::End),
        (key::Prior, KeyCode::PageUp),
        (key::Next, KeyCode::PageDown),
        (key::Left, KeyCode::Left),
        (key::Right, KeyCode::Right),
        (key::Up, KeyCode::Up),
        (key::Down, KeyCode::Down),
        (key::F1, KeyCode::F(1)),
        (key::F5, KeyCode::F(5)),
        (key::F12, KeyCode::F(12)),
    ];
    for (raw, want) in table {
        // The text xkb gives these keys (a carriage return, an escape) never becomes a char.
        assert_eq!(code(raw, Some("\r"), NONE), Some(want), "{raw:#x}");
        assert_eq!(code(raw, None, NONE), Some(want), "{raw:#x}");
    }
    let e = key_event(sym(key::Left), None, Mods { ctrl: true, alt: false, shift: true }).unwrap();
    assert_eq!(e.modifiers, KeyModifiers::CONTROL | KeyModifiers::SHIFT);
    assert_eq!(e.kind, KeyEventKind::Press);
}

#[test]
fn the_layout_decides_the_char_not_the_position() {
    assert_eq!(code(key::comma, Some(","), NONE), Some(KeyCode::Char(',')));
    assert_eq!(code(key::w, Some("w"), NONE), Some(KeyCode::Char('w')));
    // A Dvorak "," sits where QWERTY has "w": the symbol and its text say "w" or ",", not the key.
    assert_eq!(code(key::space, Some(" "), NONE), Some(KeyCode::Char(' ')));
    assert_eq!(code(0x1000e9, Some("é"), NONE), Some(KeyCode::Char('é')));
}

#[test]
fn shift_stays_on_an_upper_case_letter_only() {
    let shift = Mods { shift: true, ..NONE };
    let e = key_event(sym(key::D), Some("D"), shift).unwrap();
    assert_eq!((e.code, e.modifiers), (KeyCode::Char('D'), KeyModifiers::SHIFT));
    let e = key_event(sym(key::question), Some("?"), shift).unwrap();
    assert_eq!((e.code, e.modifiers), (KeyCode::Char('?'), KeyModifiers::NONE));
}

#[test]
fn ctrl_letter_is_lowercase_with_control() {
    let ctrl = Mods { ctrl: true, ..NONE };
    // xkb gives the control character as text; the symbol is the lower-case letter.
    let e = key_event(sym(key::p), Some("\u{10}"), ctrl).unwrap();
    assert_eq!((e.code, e.modifiers), (KeyCode::Char('p'), KeyModifiers::CONTROL));
    // With Shift too the symbol is the capital: still reported lower-case.
    let e = key_event(sym(key::P), Some("\u{10}"), Mods { ctrl: true, alt: false, shift: true }).unwrap();
    assert_eq!(e.code, KeyCode::Char('p'));
    assert!(e.modifiers.contains(KeyModifiers::CONTROL));
}

#[test]
fn shift_tab_is_backtab() {
    let shift = Mods { shift: true, ..NONE };
    // Both what xkb gives with Shift held on most layouts and on the keymaps that keep Tab.
    assert_eq!(code(key::ISO_Left_Tab, None, shift), Some(KeyCode::BackTab));
    assert_eq!(code(key::Tab, Some("\t"), shift), Some(KeyCode::BackTab));
    let e = key_event(sym(key::ISO_Left_Tab), None, shift).unwrap();
    assert!(e.modifiers.contains(KeyModifiers::SHIFT));
}

#[test]
fn a_bare_modifier_key_is_none() {
    for raw in [key::Shift_L, key::Control_L, key::Alt_L, key::Super_L, key::Caps_Lock] {
        assert_eq!(key_event(sym(raw), None, NONE), None, "{raw:#x}");
    }
}

#[test]
fn buttons_and_wheel_map_to_mouse_events() {
    let at = (7, 3);
    let kinds = [
        (Pointer::Press(0x110), MouseEventKind::Down(MouseButton::Left)),
        (Pointer::Release(0x110), MouseEventKind::Up(MouseButton::Left)),
        (Pointer::Press(0x111), MouseEventKind::Down(MouseButton::Right)),
        (Pointer::Press(0x112), MouseEventKind::Down(MouseButton::Middle)),
        (Pointer::Wheel(-1), MouseEventKind::ScrollUp),
        (Pointer::Wheel(2), MouseEventKind::ScrollDown),
    ];
    for (p, want) in kinds {
        let e = mouse_event(p, at, NONE).unwrap();
        assert_eq!((e.kind, e.column, e.row), (want, 7, 3), "{p:?}");
    }
    assert_eq!(mouse_event(Pointer::Press(0x113), at, NONE), None);
    assert_eq!(mouse_event(Pointer::Wheel(0), at, NONE), None);
    let e = mouse_event(Pointer::Press(0x110), at, Mods { ctrl: true, ..NONE }).unwrap();
    assert_eq!(e.modifiers, KeyModifiers::CONTROL);
}

#[test]
fn motion_is_a_left_drag() {
    // app/mouse.rs acts on Drag(Left) only while a slider is held (set by a left Down, cleared by
    // Up), so every motion can be reported as a drag: off a slider the App ignores it.
    let e = mouse_event(Pointer::Motion, (4, 9), NONE).unwrap();
    assert_eq!((e.kind, e.column, e.row), (MouseEventKind::Drag(MouseButton::Left), 4, 9));
}

/// The keysyms a layout can give for a character: its own symbol and text.
fn source_of(chord: &Chord) -> Option<KeyEvent> {
    let mods = Mods {
        ctrl: chord.mods.contains(KeyModifiers::CONTROL),
        alt: chord.mods.contains(KeyModifiers::ALT),
        shift: chord.mods.contains(KeyModifiers::SHIFT),
    };
    match chord.code {
        KeyCode::Char(c) => {
            let text = c.to_string();
            let utf8 = if mods.ctrl { None } else { Some(text.as_str()) };
            let mods = Mods { shift: mods.shift || c.is_uppercase(), ..mods };
            key_event(Keysym::from_char(c), utf8, mods)
        }
        other => (0xfe00..=0xffff).filter_map(|raw| key_event(sym(raw), None, mods)).find(|e| e.code == other),
    }
}

#[test]
fn every_key_the_keymap_names_has_a_wayland_source() {
    for dvorak in [false, true] {
        let km = Keymap::defaults(dvorak);
        for action in Action::ALL {
            for chord in km.keys(action) {
                let e = source_of(chord).unwrap_or_else(|| panic!("no source for {}", chord.label()));
                assert_eq!(Chord::from_event(&e), *chord, "{}", chord.label());
                assert!(km.lookup(&e).is_some(), "{}", chord.label());
            }
        }
    }
}

#[test]
fn a_control_character_text_is_not_a_char() {
    assert_eq!(key_event(sym(key::g), Some("\u{7}"), NONE), None);
}
