//! The keys the pad understands, from what xkbcommon already resolved; the held-key repeat is the caller's.
//!
//! Never: panic, or log.
//! See: docs/features/notes.md

use crate::edit::motion::Motion;
use alpheus_surface::keys::key::{KEY_1, KEY_9};
use alpheus_surface::keys::mods::Mods;
use xkeysym::{Keysym, key};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteKey {
    Char(char),
    Enter,
    Tab,
    Unindent,
    Tick,
    Backspace,
    Delete,
    WordBackspace,
    WordDelete,
    DeleteLine,
    MoveLineUp,
    MoveLineDown,
    Move {
        to: Motion,
        extend: bool,
    },
    SelectAll,
    Copy,
    Cut,
    Paste,
    Undo,
    Redo,
    SortChecked,
    EvalMath,
    ToggleFold,
    FollowLink,
    ToggleSidebar,
    GlobalSearch,
    PinTab,
    ActionMenu,
    Find,
    FindNext,
    FindPrev,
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
pub fn translate(sym: Keysym, utf8: Option<&str>, mods: Mods, raw_code: u32) -> Option<NoteKey> {
    if let Some(n) = alt_digit(raw_code, mods) {
        return Some(NoteKey::Jump(n));
    }
    if mods.alt && !mods.ctrl && !mods.logo {
        return match sym.raw() {
            key::Up | key::KP_Up => Some(NoteKey::MoveLineUp),
            key::Down | key::KP_Down => Some(NoteKey::MoveLineDown),
            _ => None,
        };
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
            key::n | key::N if !mods.shift => Some(NoteKey::NewTab),
            key::w | key::W => Some(NoteKey::CloseTab),
            key::p | key::P if mods.shift => Some(NoteKey::PinTab),
            key::backslash => Some(NoteKey::ToggleSidebar),
            key::Tab | key::ISO_Left_Tab | key::Page_Down | key::KP_Page_Down | key::Page_Up | key::KP_Page_Up => {
                let back = matches!(raw, key::ISO_Left_Tab | key::Page_Up | key::KP_Page_Up) || (raw == key::Tab && mods.shift);
                Some(if back { NoteKey::PrevTab } else { NoteKey::NextTab })
            }
            key::a | key::A => Some(NoteKey::SelectAll),
            key::c | key::C => Some(NoteKey::Copy),
            key::x | key::X => Some(NoteKey::Cut),
            key::v | key::V => Some(NoteKey::Paste),
            key::z | key::Z => Some(if mods.shift { NoteKey::Redo } else { NoteKey::Undo }),
            key::y | key::Y => Some(NoteKey::Redo),
            key::k | key::K => Some(if mods.shift { NoteKey::DeleteLine } else { NoteKey::ActionMenu }),
            key::s | key::S if mods.shift => Some(NoteKey::SortChecked),
            key::equal | key::KP_Equal => Some(NoteKey::EvalMath),
            key::period | key::KP_Decimal => Some(NoteKey::ToggleFold),
            key::o | key::O if !mods.shift => Some(NoteKey::FollowLink),
            key::f | key::F => Some(if mods.shift { NoteKey::GlobalSearch } else { NoteKey::Find }),
            key::g | key::G => Some(if mods.shift { NoteKey::FindPrev } else { NoteKey::FindNext }),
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
        key::ISO_Left_Tab => Some(NoteKey::Unindent),
        key::Tab => Some(if mods.shift { NoteKey::Unindent } else { NoteKey::Tab }),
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
        key::F3 => Some(if mods.shift { NoteKey::FindPrev } else { NoteKey::FindNext }),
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
