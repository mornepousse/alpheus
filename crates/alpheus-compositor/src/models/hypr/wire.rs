//! The shapes of Hyprland's JSON answers, as serde reads them.

use serde::Deserialize;

#[derive(Deserialize)]
pub(super) struct WorkspaceRef {
    pub(super) id: i64,
    #[serde(default)]
    pub(super) name: String,
}

#[derive(Deserialize)]
pub(super) struct Monitor {
    #[serde(default)]
    pub(super) focused: bool,
    #[serde(rename = "activeWorkspace")]
    pub(super) active: WorkspaceRef,
}

#[derive(Deserialize)]
pub(super) struct RawWorkspace {
    pub(super) id: i64,
    pub(super) name: String,
    #[serde(default)]
    pub(super) monitor: String,
    #[serde(default)]
    pub(super) windows: u16,
}

#[derive(Deserialize)]
pub(super) struct Client {
    pub(super) address: String,
    pub(super) workspace: WorkspaceRef,
    #[serde(default = "yes")]
    pub(super) mapped: bool,
    #[serde(default)]
    pub(super) class: String,
    #[serde(default)]
    pub(super) title: String,
    #[serde(default)]
    pub(super) pid: Option<u32>,
    /// 0: the focused window, 1: the one before…
    #[serde(rename = "focusHistoryID", default = "never_focused")]
    pub(super) focus_history: i64,
}

#[derive(Deserialize, Default)]
pub(super) struct RawActiveWindow {
    #[serde(default)]
    pub(super) address: String,
    #[serde(default)]
    pub(super) class: String,
    #[serde(default)]
    pub(super) title: String,
}

fn yes() -> bool {
    true
}

/// Never focused (or a Hyprland too old to say): after every other window.
fn never_focused() -> i64 {
    i64::MAX
}
