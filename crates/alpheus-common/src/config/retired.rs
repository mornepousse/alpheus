//! Keys that are on their way out, one table so the policy has a single place to read.
//!
//! Each is accepted with one log line per start for one release, then refused through the file's
//! existing unknown-key (or bad-value) rule, and leaves the table.
//!
//! One table, so the policy has a single place to read and a test can ring when a deadline
//! passes. A key's name may appear in a log line, never its value.
//!
//! See: docs/decisions.md ("A removed key warns for one release, then is refused").

/// One retired key: where it lived, what replaces it, and the version that refuses it.
pub struct RetiredKey {
    /// The file the key lives in (`bar.toml`, `theme.toml`, `colors.toml`).
    pub file: &'static str,
    /// The key or form, as the user wrote it.
    pub key: &'static str,
    /// What to write instead.
    pub replacement: &'static str,
    /// The first version that refuses the key.
    pub refused_from: &'static str,
}

/// Every key accepted through a retired path. A key leaves this table the release that refuses it;
/// 0.4.6 refused the four of 0.4.5, so the table is empty until the next one is retired.
pub const RETIRED_KEYS: &[RetiredKey] = &[];

/// The one fixed log sentence for a retired key (the key's name, never its value).
pub fn warning(k: &RetiredKey) -> String {
    format!("{}: {} is retired, use {}; it is refused from {}", k.file, k.key, k.replacement, k.refused_from)
}
