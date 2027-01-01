//! The keys' tests.

use crate::edit::keys::{NoteKey, translate};
use crate::edit::motion::Motion;
use alpheus_surface::keys::mods::Mods;
use xkeysym::{Keysym, key};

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
    assert_eq!(translate(Keysym::from_char('z'), Some("\u{1a}"), CTRL, 0), Some(NoteKey::Undo));
    assert_eq!(translate(Keysym::from_char('Z'), None, CTRL, 0), Some(NoteKey::Undo), "Caps Lock");
    assert_eq!(translate(Keysym::from_char('z'), None, CTRL_SHIFT, 0), Some(NoteKey::Redo));
    assert_eq!(translate(Keysym::from_char('y'), None, CTRL, 0), Some(NoteKey::Redo));
    assert_eq!(translate(Keysym::from_char('k'), None, CTRL_SHIFT, 0), Some(NoteKey::DeleteLine));
    assert_eq!(translate(Keysym::from_char('k'), None, CTRL, 0), Some(NoteKey::ActionMenu));
    assert_eq!(translate(Keysym::from_char('s'), None, CTRL_SHIFT, 0), Some(NoteKey::SortChecked));
    assert_eq!(translate(Keysym::from_char('p'), None, CTRL_SHIFT, 0), Some(NoteKey::PinTab));
    assert_eq!(translate(Keysym::from_char('n'), None, CTRL, 0), Some(NoteKey::NewTab));
    assert_eq!(translate(sym(key::backslash), None, CTRL, 0), Some(NoteKey::ToggleSidebar));
    assert_eq!(translate(sym(key::equal), None, CTRL, 0), Some(NoteKey::EvalMath));
    assert_eq!(translate(sym(key::period), None, CTRL, 0), Some(NoteKey::ToggleFold));
    assert_eq!(translate(Keysym::from_char('o'), None, CTRL, 0), Some(NoteKey::FollowLink));
    assert_eq!(translate(Keysym::from_char('f'), None, CTRL_SHIFT, 0), Some(NoteKey::GlobalSearch));
    assert_eq!(translate(Keysym::from_char('q'), None, CTRL, 0), None);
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
fn bare_tab_and_shift_tab_and_alt_arrows() {
    assert_eq!(translate(sym(key::Tab), Some("\t"), NONE, 0), Some(NoteKey::Tab));
    assert_eq!(translate(sym(key::ISO_Left_Tab), None, SHIFT, 0), Some(NoteKey::Unindent));
    assert_eq!(translate(sym(key::Tab), None, SHIFT, 0), Some(NoteKey::Unindent));
    assert_eq!(translate(sym(key::Up), None, ALT, 0), Some(NoteKey::MoveLineUp));
    assert_eq!(translate(sym(key::Down), None, ALT, 0), Some(NoteKey::MoveLineDown));
    assert_eq!(translate(sym(key::Left), None, ALT, 0), None);
}

#[test]
fn ctrl_f_g_and_f3_are_find_keys() {
    assert_eq!(translate(Keysym::from_char('f'), None, CTRL, 0), Some(NoteKey::Find));
    assert_eq!(translate(Keysym::from_char('F'), None, CTRL, 0), Some(NoteKey::Find));
    assert_eq!(translate(Keysym::from_char('g'), None, CTRL, 0), Some(NoteKey::FindNext));
    assert_eq!(translate(Keysym::from_char('G'), None, CTRL_SHIFT, 0), Some(NoteKey::FindPrev));
    assert_eq!(translate(sym(key::F3), None, NONE, 0), Some(NoteKey::FindNext));
    assert_eq!(translate(sym(key::F3), None, SHIFT, 0), Some(NoteKey::FindPrev));
}
