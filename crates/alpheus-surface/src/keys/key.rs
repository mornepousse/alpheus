//! `Key`, what a keyboard surface understands of a key press.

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
