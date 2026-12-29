//! `ToolsConfig`, the `[tools]` table.

use crate::tools::builtin_commands::BuiltinCommands;
use crate::tools::category_config::CategoryConfig;
use crate::tools::entry_config::{EntryConfig, letter_map};
use crate::tools::validate::{bounded, validate};
use alpheus_common::exec::argv::{Argv, optional};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ToolsConfig {
    /// `false`: no built-in entry.
    pub builtins: bool,
    /// Built-in ids never shown.
    pub hide: Vec<String>,
    /// Built-in ids also listed at the root, first, in this order.
    pub root: Vec<String>,
    /// The "Reload the bar" built-in's argv; None (`[]`) restarts the daemon in place.
    #[serde(deserialize_with = "optional")]
    pub reload: Option<Argv>,
    /// `false`: Super+X opens on the category list instead of the command panel.
    pub panel: bool,
    /// Built-in id to the letter that runs it from the panel (one lowercase ASCII letter); an unknown id is noted and ignored.
    #[serde(deserialize_with = "letter_map")]
    pub keys: BTreeMap<String, char>,
    /// The commands of the built-ins that run one (`[tools.builtin]`).
    pub builtin: BuiltinCommands,
    /// The files the Keybindings level reads (a leading `~/` is the home folder), each with the
    /// files it includes; empty: the compositor's own config. At most MAX_BINDS_FILES, none blank,
    /// each absolute or under `~/`.
    pub binds_files: Vec<String>,
    #[serde(rename = "category")]
    pub categories: Vec<CategoryConfig>,
    #[serde(rename = "entry")]
    pub entries: Vec<EntryConfig>,
}

impl Default for ToolsConfig {
    fn default() -> Self {
        ToolsConfig {
            builtins: true,
            hide: Vec::new(),
            root: Vec::new(),
            reload: None,
            panel: true,
            keys: BTreeMap::new(),
            builtin: BuiltinCommands::default(),
            binds_files: Vec::new(),
            categories: Vec::new(),
            entries: Vec::new(),
        }
    }
}

impl ToolsConfig {
    /// The file's `[tools]` as the launcher keeps it: entries numbered, everything checked, then the
    /// bounds cut (their notes go to `note`).
    pub fn checked(mut self, note: &mut dyn FnMut(&str)) -> Result<ToolsConfig, String> {
        number(&mut self);
        validate(&self)?;
        Ok(bounded(self, note))
    }
}

/// Numbers the entries by their place in the file (1-based).
fn number(t: &mut ToolsConfig) {
    for (i, e) in t.entries.iter_mut().enumerate() {
        e.position = i + 1;
    }
}
