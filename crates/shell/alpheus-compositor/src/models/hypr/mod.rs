//! Hyprland, pure parsing: the event stream's lines and the JSON replies of the four read requests.
//!
//! No I/O here (see sources::hypr, which names the two sockets). The lines are "name>>data". The stream never gives back the
//! initial state nor past urgency: state comes from the JSON responses,
//! urgency from `urgent>>` events alone.

pub mod address;
pub mod effect;
pub mod event;
pub mod model;
pub mod responses;
#[cfg(test)]
mod tests;

use crate::state::window::Window;
use crate::state::workspace::Workspace;
use address::address;
use responses::Responses;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct WorkspaceRef {
    id: i64,
    #[serde(default)]
    name: String,
}

#[derive(Deserialize)]
struct Monitor {
    #[serde(default)]
    focused: bool,
    #[serde(rename = "activeWorkspace")]
    active: WorkspaceRef,
}

#[derive(Deserialize)]
struct RawWorkspace {
    id: i64,
    name: String,
    #[serde(default)]
    monitor: String,
    #[serde(default)]
    windows: u16,
}

#[derive(Deserialize)]
struct Client {
    address: String,
    workspace: WorkspaceRef,
    #[serde(default = "yes")]
    mapped: bool,
    #[serde(default)]
    class: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    pid: Option<u32>,
    /// 0: the focused window, 1: the one before…
    #[serde(rename = "focusHistoryID", default = "never_focused")]
    focus_history: i64,
}

/// A mapped window outside special workspaces, for the launcher.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ClientInfo {
    /// Normalized (see `address`).
    address: String,
    class: String,
    title: String,
    workspace: String,
    pid: Option<u32>,
}

#[derive(Deserialize, Default)]
struct RawActiveWindow {
    #[serde(default)]
    address: String,
    #[serde(default)]
    class: String,
    #[serde(default)]
    title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Snapshot {
    /// Sorted workspaces, specials excluded, no urgency (the JSON says nothing about it).
    workspaces: Vec<Workspace>,
    /// Hyprland id of each workspace, in the same order.
    ids: Vec<i64>,
    /// Window address → id of its workspace.
    windows: BTreeMap<String, i64>,
    active: Option<(String, Window)>,
    /// Mapped windows outside special workspaces, most recently focused first.
    clients: Vec<ClientInfo>,
}

impl Snapshot {
    pub fn parse(r: &Responses) -> Result<Snapshot, String> {
        fn read<T: serde::de::DeserializeOwned>(what: &str, text: &str) -> Result<T, String> {
            serde_json::from_str(text).map_err(|e| format!("unreadable {what} response: {e}"))
        }
        let monitors: Vec<Monitor> = read("j/monitors", r.monitors)?;
        let mut workspaces: Vec<RawWorkspace> = read("j/workspaces", r.workspaces)?;
        let clients: Vec<Client> = read("j/clients", r.clients)?;
        let active: RawActiveWindow = read("j/activewindow", r.active)?;
        // Special workspaces (scratchpads): never in the bar.
        workspaces.retain(|w| !w.name.starts_with("special:"));
        // Numbered first, in order; named ones (negative id) after.
        workspaces.sort_by_key(|w| (w.id <= 0, w.id.unsigned_abs()));
        let mut out = Snapshot::default();
        for w in workspaces {
            let m = monitors.iter().find(|m| m.active.id == w.id);
            let reference = if w.id > 0 { w.id.to_string() } else { format!("name:{}", w.name) };
            out.ids.push(w.id);
            out.workspaces.push(Workspace {
                reference,
                name: w.name,
                output: w.monitor,
                windows: w.windows,
                urgent: false,
                visible: m.is_some(),
                focused: m.is_some_and(|m| m.focused),
            });
        }
        out.windows = clients.iter().map(|c| (address(&c.address), c.workspace.id)).collect();
        let mut listed: Vec<&Client> = clients.iter().filter(|c| c.mapped && !c.workspace.name.starts_with("special:")).collect();
        // Hyprland writes -1 for a window never focused: after every focused one.
        listed.sort_by_key(|c| if c.focus_history < 0 { i64::MAX } else { c.focus_history });
        out.clients = listed
            .into_iter()
            .map(|c| ClientInfo {
                address: address(&c.address),
                class: c.class.clone(),
                title: c.title.clone(),
                workspace: c.workspace.name.clone(),
                pid: c.pid,
            })
            .collect();
        if !active.address.is_empty() || !active.class.is_empty() {
            out.active = Some((address(&active.address), Window { class: active.class, title: active.title }));
        }
        Ok(out)
    }
}

fn yes() -> bool {
    true
}

/// Never focused (or a Hyprland too old to say): after every other window.
fn never_focused() -> i64 {
    i64::MAX
}
