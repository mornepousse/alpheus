//! `Edge`, a change between the two known states of Shield.

/// A change between the two known states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    On,
    Off,
}
