//! Wayland's keys and pointer turned into the crossterm events `App::on_key` and `App::on_mouse`
//! read, so the surface behaves like the terminal for the same key or click.
//!
//! Never:
//! - map a key by its position: the layout decides (xkb gives the symbol and the text, so a
//!   Dvorak "," is a `Char(',')`);
//! - read the environment or a socket: the functions are pure.
//!
//! See: docs/superpowers/specs/2026-11-28-control-center-surface-design.md.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use xkeysym::{Keysym, key};

/// The modifiers held (Super and the locks are not the program's).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mods {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

impl Mods {
    fn bits(self) -> KeyModifiers {
        let mut m = KeyModifiers::NONE;
        if self.ctrl {
            m |= KeyModifiers::CONTROL;
        }
        if self.alt {
            m |= KeyModifiers::ALT;
        }
        if self.shift {
            m |= KeyModifiers::SHIFT;
        }
        m
    }
}

/// A key press for the `App`; a repeat is another press, as crossterm reports it. `None` for a
/// key with neither a row of the table nor a character (a bare modifier, a dead key).
pub fn key_event(sym: Keysym, utf8: Option<&str>, mods: Mods) -> Option<KeyEvent> {
    let raw = sym.raw();
    let mut bits = mods.bits();
    let code = match raw {
        key::Return | key::KP_Enter => KeyCode::Enter,
        key::Escape => KeyCode::Esc,
        key::Tab if mods.shift => KeyCode::BackTab,
        key::Tab => KeyCode::Tab,
        key::ISO_Left_Tab => {
            // crossterm reports Shift+Tab as BackTab with SHIFT.
            bits |= KeyModifiers::SHIFT;
            KeyCode::BackTab
        }
        key::BackSpace => KeyCode::Backspace,
        key::Delete | key::KP_Delete => KeyCode::Delete,
        key::Insert | key::KP_Insert => KeyCode::Insert,
        key::Home | key::KP_Home => KeyCode::Home,
        key::End | key::KP_End => KeyCode::End,
        key::Prior | key::KP_Prior => KeyCode::PageUp,
        key::Next | key::KP_Next => KeyCode::PageDown,
        key::Left | key::KP_Left => KeyCode::Left,
        key::Right | key::KP_Right => KeyCode::Right,
        key::Up | key::KP_Up => KeyCode::Up,
        key::Down | key::KP_Down => KeyCode::Down,
        key::F1..=key::F12 => KeyCode::F((raw - key::F1 + 1) as u8),
        _ => {
            let c = if mods.ctrl {
                // xkb's text is a control character here; the symbol names the letter.
                sym.key_char()?.to_ascii_lowercase()
            } else {
                let c = utf8?.chars().next()?;
                if c.is_control() {
                    return None;
                }
                c
            };
            // A character carries Shift only as an upper-case letter, as crossterm reports it.
            if mods.shift && !c.is_uppercase() {
                bits -= KeyModifiers::SHIFT;
            }
            KeyCode::Char(c)
        }
    };
    Some(KeyEvent { code, modifiers: bits, kind: KeyEventKind::Press, state: KeyEventState::NONE })
}

/// What the pointer did, in Wayland's terms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pointer {
    /// A button went down (Linux button code: 0x110 left, 0x111 right, 0x112 middle).
    Press(u32),
    Release(u32),
    /// Discrete wheel steps, negative is up.
    Wheel(i32),
    Motion,
}

fn button(code: u32) -> Option<MouseButton> {
    match code {
        0x110 => Some(MouseButton::Left),
        0x111 => Some(MouseButton::Right),
        0x112 => Some(MouseButton::Middle),
        _ => None,
    }
}

/// The event `App::on_mouse` reads for `p` over `cell`. A `Motion` is a left `Drag`: the App keeps
/// the held-slider state itself (`app/mouse.rs`) and ignores a drag when none is held.
pub fn mouse_event(p: Pointer, cell: (u16, u16), mods: Mods) -> Option<MouseEvent> {
    let kind = match p {
        Pointer::Press(b) => MouseEventKind::Down(button(b)?),
        Pointer::Release(b) => MouseEventKind::Up(button(b)?),
        Pointer::Wheel(n) if n < 0 => MouseEventKind::ScrollUp,
        Pointer::Wheel(n) if n > 0 => MouseEventKind::ScrollDown,
        Pointer::Motion => MouseEventKind::Drag(MouseButton::Left),
        Pointer::Wheel(_) => return None,
    };
    Some(MouseEvent { kind, column: cell.0, row: cell.1, modifiers: mods.bits() })
}

#[cfg(test)]
mod tests;
