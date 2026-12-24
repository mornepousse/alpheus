//! `Program`, whether a tool's program is there.

/// A `[captures]` key's program, as the open found it.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Program<'a> {
    /// The key is empty: the tool is off.
    #[default]
    Unset,
    Ready,
    /// Its first word, not found on the `$PATH`.
    Missing(&'a str),
}
