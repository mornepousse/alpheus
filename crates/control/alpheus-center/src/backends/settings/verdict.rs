//! `Verdict`, what a change of a setting would do, said before it is made.

/// What a change would do, said before it is made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Applies,
    /// The daemon restarts itself to apply it; the phrase says why.
    Restarts(String),
}
