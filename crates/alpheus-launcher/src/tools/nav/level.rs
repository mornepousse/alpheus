//! `Level`, where the menu stands below its root.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Root,
    Category(usize),
    /// The choices of the catalog entry.
    Choices {
        entry: usize,
    },
    /// The text the entry asks for: one row, the typed query is its answer.
    Prompt {
        entry: usize,
    },
    /// The compositor's key bindings (`ToolsState::binds`), on the tab `bind_tab`.
    Binds,
}
