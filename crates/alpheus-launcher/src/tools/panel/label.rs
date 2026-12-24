//! `Label`, a section's title in the panel's list.

/// A section label of the All tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Label {
    Pinned,
    Recent,
    /// An index into `Catalog::categories`: its hue dot and its name in capitals.
    Category(usize),
    /// The Keybindings level's All tab: an index into `Binds::groups`, its name in capitals.
    Group(usize),
}
