//! `Choices`, the options under an entry.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choices {
    None,
    /// The configured `choices`, in order.
    Fixed(Vec<String>),
    /// `choices_cmd`: read at drill-in (never listed in the flat search, never recorded).
    Command,
}
