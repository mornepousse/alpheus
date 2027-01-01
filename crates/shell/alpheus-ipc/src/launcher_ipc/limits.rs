//! The protocol's fixed words, its size caps and how long a client waits.

use std::time::Duration;

pub const MAGIC: &str = "alpheus-launcher/1";

/// Header line, magic included, '\n' excluded.
pub const MAX_HEADER: usize = 256;

pub const MAX_PROMPT: usize = 1024;

/// Whole dmenu body (lines joined by '\n').
pub const MAX_DMENU_BYTES: usize = 4 * 1024 * 1024;

pub const MAX_LINES: usize = 100_000;

/// `error` reply text, one line.
pub const MAX_ERROR: usize = 512;

/// How long a client waits for the answer to every request but dmenu (which waits for the person).
pub const REPLY_TIMEOUT: Duration = Duration::from_secs(2);

/// `outputs-try` is answered once the compositor has answered the configuration (the daemon's
/// watchdog is 5 s).
pub const OUTPUTS_TRY_TIMEOUT: Duration = Duration::from_secs(7);

/// `shield status` runs the blocked-devices read (its own bound is 2 s) before it answers.
pub const STATUS_TIMEOUT: Duration = Duration::from_secs(4);

/// The `shield status` text, in bytes.
pub const MAX_SHIELD_BODY: usize = 16 * 1024;

/// The most a battery, night light, or Shield device reply carries (`wire/`).
pub const MAX_FEATURE_BODY: usize = 8 * 1024;

/// The most a settings reply carries (the rules and the trusted Wi-Fi names are the long lines).
pub const MAX_SETTINGS_BODY: usize = 32 * 1024;

/// `--osd show` limits: one UTF-8 icon char (≤ 4 bytes), label (≤ 128 bytes), right word (≤ 32 bytes).
pub const MAX_OSD_ICON: usize = 4;
pub const MAX_OSD_LABEL: usize = 128;
pub const MAX_OSD_WORD: usize = 32;

/// `--custom` limits: one UTF-8 icon char (≤ 4 bytes), bar text (≤ 64 bytes), tooltip (≤ 256 bytes).
pub const MAX_CUSTOM_ICON: usize = 4;
pub const MAX_CUSTOM_TEXT: usize = 64;
pub const MAX_CUSTOM_TOOLTIP: usize = 256;

/// `--notes-append` body cap in bytes (one paste/capture chunk).
pub const MAX_NOTES_APPEND: usize = 4096;

/// What a verb whose daemon side is not built yet answers; the client shows it as is.
pub const NOT_YET: &str = "not yet";
