//! `CommandsConfig`, `config.toml`'s `[commands]` table.

use serde::Deserialize;

/// External tools opened in alpheus's window (program + arguments).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CommandsConfig {
    pub mixer: Vec<String>,
    pub network: Vec<String>,
    pub bluetooth: Vec<String>,
    /// The connection profiles' editor (the Network tab's "Edit connections").
    pub connections: Vec<String>,
}

impl Default for CommandsConfig {
    fn default() -> Self {
        CommandsConfig {
            mixer: vec!["wiremix".into()],
            network: vec!["nmtui".into()],
            bluetooth: vec!["bluetui".into()],
            connections: vec!["nmtui-edit".into()],
        }
    }
}
