//! The session bus: the one connection, its codec, the tray, MPRIS, notifications and followed services.
//!
//! The tray is the watcher and the host; the followed services are the user's units and the appearance setting.

pub mod codec;
pub mod conn;
pub mod follow;
pub mod notify;
pub mod tray;
pub mod wire;
