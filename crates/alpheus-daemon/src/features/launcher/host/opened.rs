//! What the open launcher shows.

/// What is open, for `decide`: the app launcher (the calculator counts as one), a script menu, the
/// window switcher, the clipboard history, the Tools menu, its Keybindings level, or the kill list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opened {
    Apps,
    Script,
    Switcher,
    Clipboard,
    Tools,
    /// The Tools menu on its Keybindings level, opened by `--binds` or from the menu.
    Binds,
    Processes,
}
