//! `Zone`, the cells a click reaches a target through.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zone<T> {
    pub start: u16,
    /// Excluded.
    pub end: u16,
    pub target: T,
}
