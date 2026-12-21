//! The status-notifier tray's wiring on the bar; the tray itself is in `session_bus/`, and this folder
//! holds the files that connect it to the bar (`app/mod.rs`, `bridge/mod.rs`, `menu_app/mod.rs`).
//!
//! Never: start a thread, a process or a command; talk to D-Bus directly (every call goes through `Tray`).
//! See: docs/features/tray.md, docs/decisions.md ("A closed session bus is never reconnected")

mod app;
mod bridge;
pub mod menu_app;

pub(crate) use app::TrayApp;
pub(crate) use bridge::{mpris_of, notifications_of};
