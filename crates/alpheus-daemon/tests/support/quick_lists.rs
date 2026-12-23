//! The list of `guardrails.rs`'s read-only guard of the quick panel: data only, kept out of the
//! suite's file so that it stays under its size ceiling.

/// The quick panel's model and its state reader (`the_quick_model_and_its_state_reader_only_read`):
/// the files that read and decide, and write nothing. Every entry must name a file that exists.
pub const QUICK_MODEL_FILES: &[&str] = &[
    "features/quick/mod.rs",
    "alpheus-quick/lib.rs",
    "alpheus-quick/panel/mod.rs",
    "alpheus-quick/layout/mod.rs",
    "alpheus-quick/details/mod.rs",
    "alpheus-quick/panel/quick/mod.rs",
    "alpheus-quick/layout/rows.rs",
    "alpheus-quick/layout/table.rs",
    "alpheus-quick/panel/quick/keys.rs",
    "alpheus-quick/panel/quick/follow.rs",
    "alpheus-quick/layout/draw.rs",
    "alpheus-quick/panel/types.rs",
    "alpheus-quick/panel/dnd_read.rs",
    "alpheus-quick/details/bt/input.rs",
    "alpheus-common/toggle_state.rs",
    "alpheus-common/dnd_choices.rs",
    "alpheus-common/quick_argv.rs",
    "alpheus-quick/details/wifi/mod.rs",
    "alpheus-quick/details/wifi/attempt.rs",
    "alpheus-quick/details/wifi/rows.rs",
    "alpheus-quick/details/bt/mod.rs",
    "alpheus-quick/details/vpn.rs",
    "alpheus-quick/details/dnd.rs",
    "alpheus-quick/details/battery.rs",
    "alpheus-quick/details/shield/mod.rs",
    "alpheus-quick/details/shield/listing.rs",
    "alpheus-quick/panel/more.rs",
];
