//! `WorkspacesConfig`, the `[workspaces]` section.

use alpheus_common::exec::argv::Argv;
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WorkspacesConfig {
    /// Command run to go to a workspace (click, wheel); `{workspace}` and `{output}` are replaced
    /// in it. Default: `alpheus-wm`, the script shipped beside alpheus-launch that hands the reference
    /// to the running compositor's own client (docs/compositors.md, "External commands"). This command is the one write to the compositor the daemon makes:
    /// everything else it does with the compositor is a read (CONTRIBUTING.md, "The rules").
    pub command: Argv,
    /// Show one `·` dot per open window after each workspace name (default true).
    pub dots: bool,
}

impl Default for WorkspacesConfig {
    fn default() -> Self {
        WorkspacesConfig { command: Argv::fixed(&["alpheus-wm", "workspace", "{workspace}", "{output}"]), dots: true }
    }
}
