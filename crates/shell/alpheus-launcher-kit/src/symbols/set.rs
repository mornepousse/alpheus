//! `Set`, the three sets of the symbol picker.

/// The three sets of the picker, in ranking order (the derive order).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Set {
    Emoji,
    Unicode,
    Nerd,
}
