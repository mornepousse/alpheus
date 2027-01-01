//! `NotesOutcome`, what the glue does after a key.
//!
//! Never: panic, or log.
//! See: docs/features/notes.md

use crate::tabs::tab_move::TabMove;

/// What the glue does after a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotesOutcome {
    Nothing,
    Redraw,
    Close,
    /// Run the copy command on `text`; `cut`: remove the selection once it started.
    Copy {
        text: String,
        cut: bool,
    },
    /// Read the clipboard and hand the text back through `paste`.
    Paste,
    /// A tab key: the glue moves, opens or closes a tab.
    Tabs(TabMove),
    /// Toggle or focus the collapsible notebook sidebar; the glue hydrates search data and resizes.
    Sidebar {
        open: bool,
        focus_search: bool,
    },
    /// Follow a `[[Note Title]]` wiki link: jump to the matching note or create it.
    FollowLink(String),
}
