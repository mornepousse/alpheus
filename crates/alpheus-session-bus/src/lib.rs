//! The session bus: the one connection, its codec, the tray's watcher and host, MPRIS, the notification
//! server's wire, the user's units and the appearance setting.

pub mod codec;
pub mod conn;
pub mod follow;
pub mod notify;
pub mod tray;
pub mod wire;
