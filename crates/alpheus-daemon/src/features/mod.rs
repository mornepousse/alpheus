//! The daemon's features, one folder each.

pub mod auto;
pub mod battery;
pub mod calendar;
pub mod captures;
pub mod center;
pub mod clipboard;
pub mod config_errors;
pub mod displays;
pub mod dnd;
pub mod failed;
pub mod hooks;
pub mod launcher;
pub mod media;
pub mod notes;
pub mod notify;
pub mod osd;
pub mod portal;
pub mod power;
pub mod privacy;
pub mod processes;
pub mod quick;
pub mod resources;
pub mod settings;
pub mod shield;
pub mod timer;
pub mod tools;
pub mod tray;
pub mod wallpaper;
// Wi-Fi is part of the quick panel (`alpheus_quick::model::wifi`); the old path stays for its callers.
pub use alpheus_quick::model::wifi;
