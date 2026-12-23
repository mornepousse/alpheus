//! The keys a keyboard surface understands: a keysym with the layout applied, and its text.
//!
//! Never:
//! - read a scancode or a raw keycode: the layout the user chose decides what a key means (the
//!   power menu's row digits alone are read by position, in `power::position_digit`);
//! - decide what a key does: each box's own model does (`launcher::model`, `features::notes::keys`,
//!   the popups);
//! - repeat a key that must act once: the caller tells a repeat from a press
//!   (`the_keyboards_own_repeat_is_told_from_a_press`).
//!
//! See: docs/features/launcher.md, docs/features/notes.md and docs/features/quick-settings.md.

use xkeysym::{Keysym, key};

/// evdev's `KEY_1` and `KEY_9` (linux/input-event-codes.h): the top row's digit keys, read by
/// position (Alt+digit here, the power menu's rows, the notepad's tabs).
pub const KEY_1: u32 = 2;
pub const KEY_9: u32 = 10;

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
mod tests;
