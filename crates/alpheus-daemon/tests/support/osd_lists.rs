//! The list of `guardrails.rs`'s guards of the OSD: data only, kept out of the suite's file so that it
//! stays under its size ceiling.

/// The OSD's three files, each checked by the guardrails below; every entry must name a file
/// (`unmatched_entries`), so a rename cannot take one out of the checks in silence.
pub const OSD_FILES: &[&str] = &[
    "alpheus-status/osd/mod.rs",
    "features/osd/mod.rs",
    "features/osd/app/mod.rs",
    "features/osd/app/surface.rs",
    "alpheus-sources/backlight.rs",
];
