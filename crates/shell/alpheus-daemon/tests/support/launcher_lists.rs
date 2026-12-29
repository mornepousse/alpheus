//! The lists of `guardrails_launcher.rs`'s guards over the launcher's files: data only, kept beside the suite so
//! that a file cut by type adds its pieces here.

/// Quick Look's pure half, file by file, beside `files/preview/loader.rs` that the guard names itself: what
/// `files/preview/mod.rs` was before it became a list. Each is read by
/// `the_launcher_files_pure_parts_have_no_panicking_path_and_log_nothing`.
pub const PREVIEW_PURE: &[&str] = &[
    "alpheus-launcher/files/preview/mod.rs",
    "alpheus-launcher/files/preview/job.rs",
    "alpheus-launcher/files/preview/loaded.rs",
    "alpheus-launcher/files/preview/preview_content.rs",
    "alpheus-launcher/files/preview/preview_env.rs",
    "alpheus-launcher/files/preview/preview_state.rs",
    "alpheus-launcher/files/preview/regular.rs",
    "alpheus-launcher/files/preview/started.rs",
    "alpheus-launcher/files/preview/thumb.rs",
];
