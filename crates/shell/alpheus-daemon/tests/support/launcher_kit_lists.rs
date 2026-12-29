//! The lists of `guardrails.rs`'s guards over the launcher kit's files: data only, kept out of the suite's file so
//! that it stays under its size ceiling.

/// The clipboard history's pure files (and `control.rs`, which never logs either) run on each copy and must never panic (a boundary panic's
/// message embeds the text), slice a string by range nor log (a copy is private). Production code
/// only; Tasks 2 and 3 append theirs.
pub const CLIPBOARD_NO_PANIC_NO_LOG: &[&str] = &[
    "alpheus-launcher-kit/clipboard/history/mod.rs",
    "alpheus-launcher-kit/clipboard/history/clip_row.rs",
    "alpheus-launcher-kit/clipboard/history/pin_error.rs",
    "alpheus-launcher-kit/clipboard/history/pushed.rs",
    "alpheus-launcher-kit/clipboard/offer/mod.rs",
    "alpheus-launcher-kit/clipboard/offer/mime.rs",
    "alpheus-launcher-kit/clipboard/offer/password_quiet.rs",
    "alpheus-launcher-kit/clipboard/offer/skip.rs",
    "alpheus-launcher-kit/clipboard/offer/step.rs",
    "alpheus-launcher-kit/clipboard/offer/verdict.rs",
    "features/clipboard/control.rs",
    "features/clipboard/destroy.rs",
    "features/clipboard/device.rs",
    "features/clipboard/history_edit.rs",
    "features/clipboard/mod.rs",
    "features/clipboard/offer_data.rs",
    "features/clipboard/reading.rs",
    "features/clipboard/slot.rs",
    "alpheus-launcher-kit/clipboard/mod.rs",
];

/// The kill list's pure half, file by file: what `processes/mod.rs` was before it became a list. Each is read
/// by `the_kill_list_has_no_panicking_path_and_logs_fixed_words`, which never panics and logs nothing there.
pub const KILL_LIST_PURE: &[&str] = &[
    "alpheus-launcher-kit/processes/mod.rs",
    "alpheus-launcher-kit/processes/excluded.rs",
    "alpheus-launcher-kit/processes/proc_row.rs",
    "alpheus-launcher-kit/processes/proc_sample.rs",
    "alpheus-launcher-kit/processes/rows.rs",
    "alpheus-launcher-kit/processes/sig.rs",
    "alpheus-launcher-kit/processes/signal_error.rs",
    "alpheus-launcher-kit/processes/signaller.rs",
    "alpheus-launcher-kit/processes/snapshot.rs",
];

/// The kill list's glue, file by file: what `features/processes/app/mod.rs` was before the real signaller left it for
/// `signaller/`. `the_kill_list_has_no_panicking_path_and_logs_fixed_words` reads the three as one text.
pub const KILL_LIST_GLUE: [&str; 3] =
    ["features/processes/app/mod.rs", "features/processes/app/signaller/mod.rs", "features/processes/app/signaller/pidfd.rs"];
