//! `BusUser`, the client that opens the connection.

/// Who opens the connection: its failure lines are that client's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BusUser {
    Tray,
    Appearance,
    Media,
    Notifications,
    Failed,
}
