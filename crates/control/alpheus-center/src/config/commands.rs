//! `CommandsConfig`, `config.toml`'s `[commands]` table.

use alpheus_common::exec::argv::Argv;
use serde::Deserialize;

/// External tools opened in alpheus's window (program + arguments).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CommandsConfig {
    pub mixer: Argv,
    pub network: Argv,
    pub bluetooth: Argv,
    /// The connection profiles' editor (the Network tab's "Edit connections").
    pub connections: Argv,
}

impl Default for CommandsConfig {
    fn default() -> Self {
        CommandsConfig {
            mixer: Argv::fixed(&["wiremix"]),
            network: Argv::fixed(&["nmtui"]),
            bluetooth: Argv::fixed(&["bluetui"]),
            connections: Argv::fixed(&["nmtui-edit"]),
        }
    }
}
