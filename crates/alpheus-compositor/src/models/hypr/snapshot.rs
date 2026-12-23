//! `Snapshot`, the state read from the four JSON answers.

use super::address::address;
use super::responses::Responses;
use super::wire::{Client, Monitor, RawActiveWindow, RawWorkspace};
use crate::state::window::Window;
use crate::state::workspace::Workspace;
use std::collections::BTreeMap;

/// A mapped window outside special workspaces, for the launcher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ClientInfo {
    /// Normalized (see `address`).
    pub(super) address: String,
    pub(super) class: String,
    pub(super) title: String,
    pub(super) workspace: String,
    pub(super) pid: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Snapshot {
    /// Sorted workspaces, specials excluded, no urgency (the JSON says nothing about it).
    pub(super) workspaces: Vec<Workspace>,
    /// Hyprland id of each workspace, in the same order.
    pub(super) ids: Vec<i64>,
    /// Window address → id of its workspace.
    pub(super) windows: BTreeMap<String, i64>,
    pub(super) active: Option<(String, Window)>,
    /// Mapped windows outside special workspaces, most recently focused first.
    pub(super) clients: Vec<ClientInfo>,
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
