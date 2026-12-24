//! `EntryKind`, a built-in or a user's entry.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    /// An index into `BUILTINS`.
    Builtin(usize),
    /// An index into the `[[tools.entry]]` list the catalog was built from.
    User(usize),
}
