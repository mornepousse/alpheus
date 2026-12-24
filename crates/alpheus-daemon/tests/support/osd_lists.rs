//! The list of `guardrails.rs`'s guards of the OSD: data only, kept out of the suite's file so that it
//! stays under its size ceiling.

/// The OSD's files, each checked by the OSD's guardrails; every entry must name a file
/// (`unmatched_entries`), so a rename cannot take one out of the checks in silence.
pub const OSD_FILES: &[&str] = &[
    "alpheus-status/osd/mod.rs",
    "alpheus-status/osd/display.rs",
    "alpheus-status/osd/heard.rs",
    "alpheus-status/osd/passive/mod.rs",
    "alpheus-status/osd/passive/kinds.rs",
    "alpheus-status/osd/passive/track_watch.rs",
    "alpheus-status/osd/pill.rs",
    "alpheus-status/osd/rows.rs",
    "alpheus-status/osd/watch.rs",
    "features/osd/mod.rs",
    "features/osd/app/mod.rs",
    "features/osd/app/surface.rs",
    "alpheus-sources/backlight.rs",
];
