//! `ToggleConfig`, one toggle of the quick panel as the file writes it.

use alpheus_common::exec::argv::{Argv, optional};
use serde::Deserialize;

/// One configured toggle of the panel: the command its row runs, and where its
/// state is read from.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ToggleConfig {
    /// Run as given, never through a shell; absent or `[]`: the row is hidden.
    #[serde(deserialize_with = "optional")]
    pub toggle: Option<Argv>,
    /// "", `"file:<path>"` or `"process:<name>"` (`state_form`).
    pub state: String,
}
