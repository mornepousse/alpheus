//! `PanelScope`, what a reading for the quick panel covers: closed, the row, the detail.

/// What a reading for the quick panel covers: asked by the loop through a `sources::dbus::tap::Tap`,
/// read by the D-Bus thread. Ordered by what is read: `Closed` < `Row` < `Detail`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum PanelScope {
    /// The panel is closed: nothing read, nothing followed, nothing kept.
    #[default]
    Closed,
    /// The panel is open: what the list's row shows.
    Row,
    /// The list's detail is open: everything it lists too.
    Detail,
}
