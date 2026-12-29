//! `GraphLink`, a link between two nodes as the privacy rules need it.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GraphLink {
    pub output: u32,
    pub input: u32,
    pub active: bool,
}
