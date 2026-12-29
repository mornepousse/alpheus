//! `BtEntry`, a device the panel lists.

use crate::bluetooth::bt_kind::BtKind;

/// A device the panel lists. `path` is BlueZ's object path (it embeds the address: never logged);
/// `label` is the alias, cleaned and capped, `?` when nothing is left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BtEntry {
    pub path: String,
    pub label: String,
    pub kind: BtKind,
    pub paired: bool,
    pub trusted: bool,
    pub connected: bool,
}
