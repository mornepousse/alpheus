//! `systemctl --user show-environment`: `NAME=value` lines. The whole environment can hold secrets
//! (tokens exported by a shell profile), so only the names asked for are ever kept.
//!
//! Never:
//! - launch a tool or open a file: the backend does that, and these only read what it printed;
//! - keep a field the view does not show: what journald or `coredumpctl` adds is dropped at the
//!   parse, so a secret in the environment or a command line is never carried;
//! - trust a text: everything from outside passes `text::clean_line` before it is kept.
//!
//! See: docs/features/control-center.md ("Diag"), docs/decisions.md (the Diag entries),
//! AGENTS.md ("No private data in fixtures or logs").

use alpheus_common::text::clean_line;

/// The `(name, value)` of each of `names` found in `stdout`, in the order of `names`.
pub fn session_vars(stdout: &str, names: &[&str]) -> Vec<(String, String)> {
    names
        .iter()
        .filter_map(|name| {
            stdout.lines().find_map(|line| {
                let value = line.strip_prefix(name)?.strip_prefix('=')?;
                // systemd quotes a value holding odd characters as $'…'.
                let value = value.strip_prefix("$'").and_then(|v| v.strip_suffix('\'')).unwrap_or(value);
                Some((name.to_string(), clean_line(value, 256)))
            })
        })
        .collect()
}
