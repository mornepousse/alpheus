//! `ActionsConfig`, the `[actions]` section, and its check.

use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ActionsConfig {
    /// Opens alpheus on a tab (left click on volume, network, Bluetooth, battery, `failed`);
    /// `{tab}` becomes home, sound, network, bluetooth or diagnostics (the TUI's `--tab`).
    /// Default `[]`: the managed window, on that tab (`center/`); a set command is run as given.
    pub open_tab: Vec<String>,
    /// Right click on the resources, and the popup's `Monitor…` row (the left click opens the
    /// popup): a system monitor. Default: btop in
    /// foot (2026-10-05: lightness — foot measures ≈ 9.9 MB
    /// PSS against ≈ 92.6 MB for alacritty, for the same TUI).
    pub resources: Vec<String>,
}

impl Default for ActionsConfig {
    fn default() -> Self {
        ActionsConfig { open_tab: Vec::new(), resources: ["foot", "-e", "btop"].map(String::from).to_vec() }
    }
}

pub(crate) fn check_commands(actions: &ActionsConfig) -> Result<(), String> {
    // `open_tab` may be empty: the managed window. A set one needs a program.
    for (key, command, may_be_empty) in [("actions.open_tab", &actions.open_tab, true), ("actions.resources", &actions.resources, false)] {
        if command.first().is_none_or(|p| p.trim().is_empty()) && !(may_be_empty && command.is_empty()) {
            return Err(format!("{key} empty (expected: [\"program\", \"argument\", …])"));
        }
    }
    Ok(())
}
