//! `PowerEntryConfig`, one `[[power.entry]]` row.

use alpheus_common::exec::argv::Argv;
use serde::Deserialize;

/// One `[[power.entry]]`: a row of the user's own in the ⏻ menu.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PowerEntryConfig {
    /// The row's label, 1 to 24 characters.
    pub name: String,
    /// One character; None shows `•`.
    #[serde(default)]
    pub icon: Option<String>,
    /// The argv run as given, never through a shell.
    pub run: Argv,
    /// Asks first, as Reboot and Power off do.
    #[serde(default)]
    pub confirm: bool,
    /// This row's own countdown, 0 to 30, over the global one.
    #[serde(default)]
    pub countdown: Option<u8>,
}
