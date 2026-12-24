//! `TrayIcon`, what the bar draws for one item.

use crate::session::tray::icon::Icon;
use crate::session::tray::item_key::ItemKey;
use crate::session::tray::status::Status;

/// What the bar draws for one item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayIcon {
    pub key: ItemKey,
    pub icon: Icon,
    pub status: Status,
}
