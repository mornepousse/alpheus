//! `Bind`, one key binding as the cheatsheet shows it.

/// One binding: its combo as printed (`Super+Shift+A`), its description, its command as written
/// (variables expanded), and indexes into `Binds::groups` and `Binds::files`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bind {
    pub combo: String,
    pub description: String,
    pub command: String,
    pub group: usize,
    pub file: usize,
}
