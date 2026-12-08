//! Keys that are on their way out: each is accepted with one log line per start for one release,
//! then refused through the file's existing unknown-key rule.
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

/// The 7-key `colors.toml` (`bg fg accent muted surface error ok`), beside the 16 roles.
pub const COLORS_SEVEN_KEYS: RetiredKey =
    RetiredKey { file: "colors.toml", key: "the 7-key form", replacement: "the 16 roles", refused_from: "0.4.6" };

/// `style = "translucent"`, the old name of `ghost` (0.4.1).
pub const STYLE_TRANSLUCENT: RetiredKey =
    RetiredKey { file: "theme.toml", key: "style = \"translucent\"", replacement: "style = \"ghost\"", refused_from: "0.4.6" };

/// `[tray] tooltips`, the old spelling (0.2.0) of the top-level `tooltips`.
pub const TRAY_TOOLTIPS: RetiredKey =
    RetiredKey { file: "bar.toml", key: "[tray] tooltips", replacement: "the top-level tooltips", refused_from: "0.4.6" };

/// `[resources] graph`: parsed and ignored since before 0.1.0 (the sparkline is gone).
pub const RESOURCES_GRAPH: RetiredKey =
    RetiredKey { file: "bar.toml", key: "[resources] graph", replacement: "(none, ignored)", refused_from: "0.4.6" };

/// Every key accepted through a retired path. A key leaves this table the release that refuses it.
pub const RETIRED_KEYS: &[RetiredKey] = &[COLORS_SEVEN_KEYS, STYLE_TRANSLUCENT, TRAY_TOOLTIPS, RESOURCES_GRAPH];

/// The one fixed log sentence for a retired key (the key's name, never its value).
pub fn warning(k: &RetiredKey) -> String {
    format!("{}: {} is retired, use {}; it is refused from {}", k.file, k.key, k.replacement, k.refused_from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_warning_names_key_replacement_and_version() {
        let sample = RetiredKey { file: "bar.toml", key: "[tray] tooltips", replacement: "tooltips", refused_from: "0.4.6" };
        assert_eq!(warning(&sample), "bar.toml: [tray] tooltips is retired, use tooltips; it is refused from 0.4.6");
        for k in RETIRED_KEYS {
            let w = warning(k);
            assert!(w.contains(k.key) && w.contains(k.replacement) && w.contains(k.refused_from));
        }
    }
}
