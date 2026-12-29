//! `Property`, what a `Get` may read.

use crate::tray::prop::Prop;

/// Which property a `Get` reads: an item's, or another watcher's item list (host-only mode).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Property {
    Item(Prop),
    RegisteredItems,
    /// The user manager's `NFailedUnits` (the Manager interface).
    NFailedUnits,
}
