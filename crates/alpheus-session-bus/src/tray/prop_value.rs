//! `PropValue`, an item property as it was decoded.

use alpheus_sources::session::tray::status::Status;

/// A decoded property value (`ToolTip` reduced to its title; pixmaps never decoded).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PropValue {
    Text(String),
    Status(Status),
    Path(String),
    Bool(bool),
}
