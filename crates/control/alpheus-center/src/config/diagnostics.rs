//! `DiagnosticsConfig`, `config.toml`'s `[diagnostics]` table, and its bounds.

use super::check::{Check, RawCheck};
use alpheus_common::exec::argv::{Argv, optional};
use serde::Deserialize;

/// The Diag tab (`[diagnostics]`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DiagnosticsConfig {
    /// The bug report's clipboard program (argv; the report goes on its standard input); `[]`
    /// disables Copy.
    #[serde(deserialize_with = "optional")]
    pub copy: Option<Argv>,
    /// Restart and reset-failed on system units, in the TUI's own window (polkit asks there).
    pub system_actions: bool,
    /// `NRestarts` at or above this is "restarting in a loop" (1..=1000).
    pub restart_loop: u32,
    /// Entries read when the journal view opens (1..=5000).
    pub journal_lines: u32,
    /// Declared health checks (at most 8), built by `normalise` from the file's.
    #[serde(skip)]
    pub checks: Vec<Check>,
    /// `checks` as the file writes them.
    #[serde(rename = "checks")]
    raw_checks: Vec<RawCheck>,
}

impl Default for DiagnosticsConfig {
    fn default() -> Self {
        DiagnosticsConfig {
            copy: Some(Argv::fixed(&["wl-copy"])),
            system_actions: true,
            restart_loop: 3,
            journal_lines: 500,
            checks: Vec::new(),
            raw_checks: Vec::new(),
        }
    }
}

impl DiagnosticsConfig {
    /// Puts an out-of-range value back to its default, builds the checks and drops a bad or surplus
    /// one, one sentence each.
    pub(super) fn normalise(&mut self) -> Vec<String> {
        let default = DiagnosticsConfig::default();
        let mut warnings = Vec::new();
        if !(1..=1000).contains(&self.restart_loop) {
            warnings.push(format!("[diagnostics] restart_loop {} is outside 1-1000: using {}", self.restart_loop, default.restart_loop));
            self.restart_loop = default.restart_loop;
        }
        if !(1..=5000).contains(&self.journal_lines) {
            warnings.push(format!("[diagnostics] journal_lines {} is outside 1-5000: using {}", self.journal_lines, default.journal_lines));
            self.journal_lines = default.journal_lines;
        }
        let declared = std::mem::take(&mut self.raw_checks);
        let count = declared.len();
        self.checks = declared.into_iter().filter_map(RawCheck::checked).collect();
        if self.checks.len() < count {
            warnings.push("[diagnostics] a check with a bad name or run, or a fix over 200 characters was ignored".into());
        }
        if self.checks.len() > 8 {
            self.checks.truncate(8);
            warnings.push("[diagnostics] more than 8 checks: the first 8 are kept".into());
        }
        warnings
    }
}
