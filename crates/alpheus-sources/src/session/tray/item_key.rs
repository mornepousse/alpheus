//! `ItemKey`, a tray item: its owner's unique name and its object path.

/// An item: its owner's unique name (":1.N", never a well-known name) and its object path.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ItemKey {
    pub owner: String,
    pub path: String,
}
