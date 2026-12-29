//! The status-notifier tray's wiring on the bar.
//!
//! The tray itself is in `alpheus-session-bus`'s `tray/`; this folder holds the files that
//! connect it to the bar (`app/mod.rs`, `bridge/mod.rs`, `menu_app/mod.rs`).
//!
//! Never: start a thread, a process or a command; talk to D-Bus directly (every call goes through `Tray`).
//! See: docs/features/tray.md, docs/decisions.md ("A closed session bus is never reconnected")

mod app;
mod bridge;
pub(crate) use bridge::{tray_icons_redraw, tray_menu_closed, tray_menu_gone_with_bus, tray_menu_open};
mod hover;
mod menu;
pub mod menu_app;

pub(crate) use app::TrayApp;
pub(crate) use hover::{Hover, HoverChange, HoverKey, HoverRef, over, owner_gone, shown_text, tooltip_columns, tooltip_row, zone_moved};
pub(crate) use menu::{Menu, MenuAction};

#[cfg(test)]
mod tests;
