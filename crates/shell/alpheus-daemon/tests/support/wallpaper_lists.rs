//! The list of `guardrails.rs`'s guard of the wallpaper picker: data only, kept out of the suite's file so
//! that it stays under its size ceiling.

/// The wallpaper picker's pure files: no panicking path (a file name or the folder may sit in a
/// message), no log (a name, the folder or an argv never reaches one), no slicing by range.
/// Production code only; the setter and the glue are pinned by their own test.
pub const WALLPAPER_PURE: &[&str] = &[
    "features/wallpaper/mod.rs",
    "alpheus-config/wallpaper.rs",
    "features/wallpaper/decode/mod.rs",
    "features/wallpaper/decode/format.rs",
    "features/wallpaper/decode/from_jpeg.rs",
    "features/wallpaper/decode/from_png.rs",
    "features/wallpaper/decode/image.rs",
    "features/wallpaper/decode/refused.rs",
    "features/wallpaper/decode/size.rs",
    "features/wallpaper/job/mod.rs",
    "features/wallpaper/job/intent.rs",
    "features/wallpaper/job/purpose.rs",
    "features/wallpaper/job/view.rs",
    "features/wallpaper/app/choice.rs",
    "features/wallpaper/app/thread.rs",
];
