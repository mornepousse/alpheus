//! The status-notifier tray's wiring on the bar; the tray itself is in `session_bus/`, and this folder
//! holds the files that connect it to the bar (`app/mod.rs`, `bridge/mod.rs`, `menu_app/mod.rs`).
//!
//! Never: start a thread, a process or a command; talk to D-Bus directly (every call goes through `Tray`).
//! See: docs/features/tray.md, docs/decisions.md ("A closed session bus is never reconnected")

mod app;
mod bridge;
pub(crate) use bridge::{tray_icons_redraw, tray_menu_closed, tray_menu_gone_with_bus, tray_menu_open};
pub mod hover;
pub mod menu;
pub mod menu_app;

pub(crate) use app::TrayApp;
