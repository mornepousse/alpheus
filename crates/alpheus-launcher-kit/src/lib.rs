//! The sources the launcher lists, each self-contained: the calculator, the desktop entries and their scan, the lists of the configured sources, the recent files' readers, the symbol tables, the usage history, the clipboard's history and the rules of an offer, and the kill list's process table.
pub mod calc;
pub mod clipboard;
pub mod desktop;
pub mod files;
pub mod history;
pub mod processes;
pub mod scan;
pub mod sources;
pub mod symbols;
