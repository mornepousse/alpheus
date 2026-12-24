//! `Stage`, where the entry of a new password is.

/// Where a new password is: a single entry, the first of two, or its repeat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Single,
    NewFirst,
    NewRepeat,
}
