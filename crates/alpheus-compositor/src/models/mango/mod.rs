//! Mango (0.18), pure parsing of the snapshots of its two `watch` connections.
//!
//! No I/O here (see sources::mango). One JSON object per line, each a full state — `{"monitors":[…]}` and
//! `{"clients":[…]}`. Unknown fields are ignored and missing ones take their default (`appid` may
//! be null); `last_open_surface` (layer surfaces, the bar's own included) is never read. Mango
//! gives no focus history: the model keeps one (`mru`). The keyboard layout and bind mode
//! (`keyboardlayout`, `keymode`, per monitor) reach the state only with `Model::new(true)`.

#[cfg(test)]
mod tests;
pub mod watch;

use crate::state::compositor_state::CompositorState;
use crate::state::nesting::{MAX_NESTING, too_deep};
use crate::state::toplevel::Toplevel;
use crate::state::window::Window;
use crate::state::workspace::Workspace;
use alpheus_base::text::clean;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use watch::Watch;

/// Bounds: what is past them is dropped, never an error.
pub const MAX_OUTPUTS: usize = 16;
pub const MAX_TAGS: u32 = 32;
pub const MAX_CLIENTS: usize = 512;

#[derive(Debug, Clone, Deserialize)]
struct Tag {
    #[serde(default)]
    index: u32,
    #[serde(default)]
    is_active: bool,
    #[serde(default)]
    is_urgent: bool,
    #[serde(default)]
    client_count: u32,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct ActiveClient {
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    appid: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct Monitor {
    #[serde(default)]
    name: String,
    #[serde(default)]
    active: bool,
    #[serde(default)]
    tag_num: Option<u32>,
    #[serde(default)]
    tags: Vec<Tag>,
    #[serde(default)]
    active_tags: Vec<i64>,
    #[serde(default)]
    active_client: Option<ActiveClient>,
    /// The bind mode ("default"); published only with `Model::keyboard`.
    #[serde(default)]
    keymode: Option<String>,
    /// The layout's name ("English (US)"); published only with `Model::keyboard`.
    #[serde(default)]
    keyboardlayout: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct Client {
    #[serde(default)]
    id: Option<u64>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    appid: Option<String>,
    #[serde(default)]
    pid: Option<u32>,
    #[serde(default)]
    tags: Vec<u32>,
    #[serde(default)]
    is_focused: bool,
}

/// One line of either watch: its list, or Mango's refusal.
#[derive(Deserialize)]
struct Line {
    #[serde(default)]
    error: Option<Value>,
    #[serde(default)]
    monitors: Option<Vec<Monitor>>,
    #[serde(default)]
    clients: Option<Vec<Client>>,
}

#[derive(Debug, Default)]
pub struct Model {
    monitors: Option<Vec<Monitor>>,
    clients: Option<Vec<Client>>,
    /// The focused client of the last clients snapshot.
    focused: Option<u64>,
    /// Ids that had focus, oldest first, the most recent last; only ids of the last snapshot.
    mru: Vec<u64>,
    /// The keyboard is wanted: `state` carries the layout and the mode. Off, a layout switch
    /// changes no state: the compositor thread still reads and parses the snapshot, but it
    /// publishes nothing, so the main loop does not wake.
    keyboard: bool,
}

/// An optional label from Mango, cleaned and capped (`text::clean`); null or absent: empty.
fn label(s: &Option<String>) -> String {
    clean(s.as_deref().unwrap_or(""))
}

impl Model {
    /// A model that reads the keyboard layout and mode when `keyboard`; `Model::default()` does not.
    pub fn new(keyboard: bool) -> Model {
        Model { keyboard, ..Model::default() }
    }

    /// Takes one line of `watch`. Mango's refusal, a line that is not a JSON object, or one without
    /// the list its watch sends is an error: the source ends the session on it, and the
    /// model keeps what it had.
    pub fn apply(&mut self, watch: Watch, line: &str) -> Result<(), String> {
        // Refused before serde_json recurses into it: deep nesting would overflow the compositor
        // thread's stack in a debug build.
        if too_deep(line.as_bytes()) {
            return Err(format!("unreadable mango line: nested past {MAX_NESTING} levels"));
        }
        let l: Line = serde_json::from_str(line)
            .map_err(|e| format!("unreadable mango line: {:?} at line {} column {}", e.classify(), e.line(), e.column()))?;
        if let Some(e) = l.error {
            return Err(format!("mango refused: {}", clean(&e.to_string())));
        }
        match watch {
            Watch::Monitors => {
                let mut monitors = l.monitors.ok_or_else(|| "a mango monitors line without \"monitors\"".to_string())?;
                monitors.truncate(MAX_OUTPUTS);
                self.monitors = Some(monitors);
            }
            Watch::Clients => {
                let mut clients = l.clients.ok_or_else(|| "a mango clients line without \"clients\"".to_string())?;
                clients.truncate(MAX_CLIENTS);
                self.follow_focus(&clients);
                self.clients = Some(clients);
            }
        }
        Ok(())
    }

    /// A snapshot whose focused id changed moves that id to the end of `mru`; ids no longer
    /// present are dropped (so `mru` never outgrows the snapshot, at most MAX_CLIENTS).
    fn follow_focus(&mut self, clients: &[Client]) {
        let now = clients.iter().find(|c| c.is_focused).and_then(|c| c.id);
        if now != self.focused {
            if let Some(id) = now {
                self.mru.retain(|m| *m != id);
                self.mru.push(id);
            }
            self.focused = now;
        }
        let present: HashSet<u64> = clients.iter().filter_map(|c| c.id).collect();
        self.mru.retain(|id| present.contains(id));
    }

    /// Both first snapshots have arrived: nothing is published before (no half-read state).
    pub fn ready(&self) -> bool {
        self.monitors.is_some() && self.clients.is_some()
    }

    pub fn state(&self) -> CompositorState {
        let monitors = self.monitors.as_deref().unwrap_or_default();
        let mut workspaces = Vec::new();
        for m in monitors {
            let output = clean(&m.name);
            // Mango's overview: tag 0 active, or none.
            let overview = m.active_tags.is_empty() || m.active_tags.contains(&0);
            let last = m.tag_num.unwrap_or(MAX_TAGS).min(MAX_TAGS);
            let mut tags: Vec<&Tag> = m.tags.iter().filter(|t| (1..=last).contains(&t.index)).collect();
            tags.sort_by_key(|t| t.index);
            tags.dedup_by_key(|t| t.index);
            let lowest = tags.first().map(|t| t.index);
            let before = workspaces.len();
            for t in tags {
                let visible = t.is_active && !overview;
                // Waybar's hide-empty: Mango always exposes all its tags.
                if t.client_count == 0 && !visible && !t.is_urgent {
                    continue;
                }
                workspaces.push(Workspace {
                    name: t.index.to_string(),
                    reference: t.index.to_string(),
                    output: output.clone(),
                    windows: t.client_count.min(u32::from(u16::MAX)) as u16,
                    urgent: t.is_urgent,
                    visible,
                    focused: visible && m.active,
                });
            }
            // An output left with no tag (the overview on an empty screen) keeps its lowest one,
            // not visible and empty: otherwise its bar would fall back to every output's tags
            // (`workspaces_of`) and a click would act on another output.
            if let Some(index) = lowest.filter(|_| workspaces.len() == before) {
                workspaces.push(Workspace {
                    name: index.to_string(),
                    reference: index.to_string(),
                    output: output.clone(),
                    windows: 0,
                    urgent: false,
                    visible: false,
                    focused: false,
                });
            }
        }
        let window = monitors.iter().find(|m| m.active).and_then(|m| m.active_client.as_ref()).and_then(|c| {
            let (class, title) = (label(&c.appid), label(&c.title));
            (!class.is_empty() || !title.is_empty()).then_some(Window { class, title })
        });
        let clients = self.clients.as_deref().unwrap_or_default();
        let by_id: HashMap<u64, &Client> = clients.iter().filter_map(|c| Some((c.id?, c))).collect();
        let ranked: HashSet<u64> = self.mru.iter().copied().collect();
        let never = clients.iter().filter(|c| c.id.is_some_and(|id| !ranked.contains(&id)));
        // Hyprland's order: the previous window first, older ones next, never-focused windows
        // after them, the newest (focused, or most recent while nothing is) last.
        let recent: Vec<&Client> = self.mru.iter().filter_map(|id| by_id.get(id).copied()).collect();
        let (newest, older) = match recent.split_last() {
            Some((n, o)) => (Some(*n), o),
            None => (None, &[][..]),
        };
        let toplevels = older
            .iter()
            .rev()
            .copied()
            .chain(never)
            .chain(newest)
            .map(|c| Toplevel {
                selector: format!("id:{}", c.id.unwrap_or_default()),
                class: label(&c.appid),
                title: label(&c.title),
                workspace: c.tags.first().map(u32::to_string).unwrap_or_default(),
                focused: c.is_focused,
                pid: c.pid,
            })
            .collect();
        // Mango keeps a layout and a mode per monitor; the active one's is the keyboard's.
        let (layout, mode) = match monitors.iter().find(|m| m.active).or_else(|| monitors.first()).filter(|_| self.keyboard) {
            Some(m) => (named(&m.keyboardlayout), named(&m.keymode)),
            None => (None, None),
        };
        CompositorState { workspaces, window, toplevels, layout, mode, ..Default::default() }
    }
}

/// A name from Mango through `label`; absent, null or empty: None.
fn named(s: &Option<String>) -> Option<String> {
    Some(label(s)).filter(|s| !s.is_empty())
}
