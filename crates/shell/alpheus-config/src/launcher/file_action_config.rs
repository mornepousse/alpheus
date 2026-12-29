//! `FileActionConfig`, one `[[file_actions]]` table.

use alpheus_common::exec::argv::Argv;
use serde::Deserialize;

/// One `[[file_actions]]` table: a program run on the selected file, no shell.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileActionConfig {
    pub name: String,
    pub run: Argv,
}
