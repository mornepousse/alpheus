//! `Tab`, a tab of the panel's strip.

/// A tab of the strip: All, then each category that holds a tool, in category order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    All,
    /// An index into `Catalog::categories`.
    Category(usize),
}
