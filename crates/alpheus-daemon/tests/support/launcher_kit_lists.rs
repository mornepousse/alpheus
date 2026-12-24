//! The lists of `guardrails.rs`'s guards over the launcher kit's files: data only, kept out of the suite's file so
//! that it stays under its size ceiling.

/// The clipboard history's pure files (and `control.rs`, which never logs either) run on each copy and must never panic (a boundary panic's
/// message embeds the text), slice a string by range nor log (a copy is private). Production code
/// only; Tasks 2 and 3 append theirs.
pub const CLIPBOARD_NO_PANIC_NO_LOG: &[&str] = &[
    "alpheus-launcher-kit/clipboard/history/mod.rs",
    "alpheus-launcher-kit/clipboard/offer/mod.rs",
    "features/clipboard/control.rs",
    "features/clipboard/device/mod.rs",
    "features/clipboard/mod.rs",
    "alpheus-launcher-kit/clipboard/mod.rs",
];
