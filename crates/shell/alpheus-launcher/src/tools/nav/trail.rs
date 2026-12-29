//! `Trail`, what a row shows at its right.

/// What a row shows at its right edge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trail {
    None,
    /// ` ›`: a category, or an entry with choices.
    Chevron,
    /// The quick panel's switch, for a state that is known.
    Switch(bool),
    /// A flat search's row: its category, dimmed after the entry (empty for a root entry); a dim
    /// row's reason, in any list.
    Category(String),
}
