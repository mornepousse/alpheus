//! `PrivacyConfig`, the `[privacy]` section.

use serde::Deserialize;
use std::path::PathBuf;

/// `[privacy]`: the apps never shown (`ignore`) and, for the camera scan, where
/// devices and processes are listed (`dev_dir`, `proc_dir`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PrivacyConfig {
    /// App names left out of the indicators, compared whole and case-insensitively.
    pub ignore: Vec<String>,
    /// Where video devices are listed (watched, never opened).
    pub dev_dir: PathBuf,
    /// Where processes are listed (their `comm` and open files are read).
    pub proc_dir: PathBuf,
}

impl Default for PrivacyConfig {
    fn default() -> Self {
        PrivacyConfig { ignore: Vec::new(), dev_dir: PathBuf::from("/dev"), proc_dir: PathBuf::from("/proc") }
    }
}
