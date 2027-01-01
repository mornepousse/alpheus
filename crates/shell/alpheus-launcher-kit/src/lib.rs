//! The sources the launcher lists, each self-contained, one folder per source.
//!
//! They are the calculator, the desktop entries and their scan, the lists of the configured sources, the recent files' readers, the symbol tables, the usage history, the clipboard's history and the rules of an offer, and the kill list's process table.
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr))]

pub mod calc;
pub mod clipboard;
pub mod desktop;
pub mod files;
pub mod processes;
pub mod scan;
pub mod snippets;
pub mod sources;
pub mod symbols;
pub mod usage;
