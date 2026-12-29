//! `ActionsConfig`, the `[actions]` section.

use alpheus_common::exec::argv::{Argv, optional};
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ActionsConfig {
    /// Opens alpheus on a tab (left click on volume, network, Bluetooth, battery, `failed`);
    /// `{tab}` becomes home, sound, network, bluetooth or diagnostics (the TUI's `--tab`).
    /// Default `[]`: the managed window, on that tab (`center/`); a set command is run as given.
    #[serde(deserialize_with = "optional")]
    pub open_tab: Option<Argv>,
    /// Right click on the resources, and the popup's `Monitor…` row (the left click opens the
    /// popup): a system monitor. Default: btop in
    /// foot (2026-10-05: lightness — foot measures ≈ 9.9 MB
    /// PSS against ≈ 92.6 MB for alacritty, for the same TUI).
    pub resources: Argv,
}

impl Default for ActionsConfig {
    fn default() -> Self {
        ActionsConfig { open_tab: None, resources: Argv::fixed(&["foot", "-e", "btop"]) }
    }
}
