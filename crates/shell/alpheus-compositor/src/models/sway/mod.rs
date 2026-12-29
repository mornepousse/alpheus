//! Sway (1.12), pure parsing of the replies to GET_WORKSPACES and GET_TREE.
//!
//! No I/O here (see sources::sway). Both are read again after each burst of events. Workspaces in GET_WORKSPACES' order; the
//! window counts, the focused window and the launcher's list from the tree, walked without
//! recursion (bounded depth) along each container's `focus` array, most recent first. The
//! scratchpad (`__i3` output, `__i3_scratch` workspace) is skipped. `Model` keeps one focus
//! history across workspaces (Sway's arrays are per container) for the launcher's order and,
//! with `Model::keyboard(true)` only, the keyboard layout (GET_INPUTS once, then the `input`
//! events) and the bind mode (the `mode` events: none before the first).

#[cfg(test)]
mod tests;
mod tree;

use crate::state::compositor_state::CompositorState;
use crate::state::nesting::too_deep;
use crate::state::toplevel::Toplevel;
use crate::state::window::Window;
use crate::state::workspace::Workspace;
use alpheus_base::text::clean;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use tree::{flag, parse, text, windows};

/// Bounds: what is past them is dropped, never an error.
pub const MAX_WORKSPACES: usize = 64;
pub const MAX_WINDOWS: usize = 512;
pub const MAX_DEPTH: usize = 64;
const SCRATCHPAD: &str = "__i3_scratch";
const SCRATCH_OUTPUT: &str = "__i3";

/// A window of the tree: a node with a `pid`.
struct Found {
    id: u64,
    class: String,
    title: String,
    /// The enclosing workspace's raw name (the counts' key).
    workspace: String,
    focused: bool,
    pid: Option<u32>,
}

/// The part of a window event the history reads; everything else is skipped.
#[derive(serde::Deserialize)]
struct WindowEvent {
    change: String,
    container: Container,
}

#[derive(serde::Deserialize)]
struct Container {
    id: u64,
}

/// One input device of GET_INPUTS, or an `input` event's: the keyboard's active layout.
#[derive(serde::Deserialize)]
struct Input {
    #[serde(rename = "type")]
    kind: String,
    xkb_active_layout_name: Option<String>,
}

impl Input {
    /// A keyboard's layout name, cleaned; a pointer, or a keyboard with no name: None.
    fn layout(&self) -> Option<String> {
        if self.kind != "keyboard" {
            return None;
        }
        Some(clean(self.xkb_active_layout_name.as_deref()?)).filter(|n| !n.is_empty())
    }
}

#[derive(serde::Deserialize)]
struct InputEvent {
    change: String,
    input: Input,
}

/// A `mode` event: `change` is the mode's name.
#[derive(serde::Deserialize)]
struct ModeEvent {
    change: String,
}

/// Sway keeps a focus order per container only; the model keeps one across workspaces, fed by
/// the window events' `focus` changes and each tree's focused window.
#[derive(Debug, Default)]
pub struct Model {
    /// Con ids that had focus, oldest first, the most recent last; at most MAX_WINDOWS, and after
    /// each tree only ids it holds.
    mru: Vec<u64>,
    /// The keyboard is wanted: `inputs`, `input_event` and `mode_event` are read, and the states
    /// carry `layout` and `mode`. Off, they read nothing.
    keyboard: bool,
    layout: Option<String>,
    mode: Option<String>,
}

impl Model {
    /// A model that follows the keyboard layout and mode when `keyboard`; `Model::default()` does not.
    pub fn keyboard(keyboard: bool) -> Model {
        Model { keyboard, ..Model::default() }
    }

    /// GET_INPUTS' reply: the first keyboard with a layout name gives the layout. Unreadable, or
    /// no such keyboard: unchanged, never an error.
    pub fn inputs(&mut self, reply: &[u8]) {
        if !self.keyboard {
            return;
        }
        if let Some(layout) = read::<Vec<Input>>(reply).and_then(|list| list.iter().find_map(Input::layout)) {
            self.layout = Some(layout);
        }
    }

    /// An `input` event: a keyboard's new layout (`xkb_layout`) or new keymap (`xkb_keymap`)
    /// names the layout, the last keyboard that changed winning. Anything else (a device added or
    /// removed, a pointer), or an unreadable payload: unchanged.
    pub fn input_event(&mut self, payload: &[u8]) {
        if !self.keyboard {
            return;
        }
        if let Some(e) = read::<InputEvent>(payload)
            && matches!(e.change.as_str(), "xkb_layout" | "xkb_keymap")
            && let Some(layout) = e.input.layout()
        {
            self.layout = Some(layout);
        }
    }

    /// A `mode` event names the mode now in force ("default" included); empty or unreadable:
    /// unchanged.
    pub fn mode_event(&mut self, payload: &[u8]) {
        if !self.keyboard {
            return;
        }
        if let Some(e) = read::<ModeEvent>(payload) {
            let mode = clean(&e.change);
            if !mode.is_empty() {
                self.mode = Some(mode);
            }
        }
    }

    /// `last` with the model's layout and mode: what an `input` or `mode` event changes, without
    /// reading the tree again.
    pub fn with_keyboard(&self, last: &CompositorState) -> CompositorState {
        CompositorState { layout: self.layout.clone(), mode: self.mode.clone(), ..last.clone() }
    }

    fn focus(&mut self, id: u64) {
        self.mru.retain(|m| *m != id);
        self.mru.push(id);
        if self.mru.len() > MAX_WINDOWS {
            self.mru.drain(..self.mru.len() - MAX_WINDOWS);
        }
    }

    /// One event's payload: a window `focus` change moves its container to the end of the
    /// history. Anything else, or an unreadable payload, changes nothing (an event is otherwise
    /// only a cue to read the state again).
    pub fn event(&mut self, payload: &[u8]) {
        if too_deep(payload) {
            return;
        }
        if let Ok(e) = serde_json::from_slice::<WindowEvent>(payload)
            && e.change == "focus"
        {
            self.focus(e.container.id);
        }
    }

    pub fn state(&mut self, workspaces: &[u8], tree: &[u8]) -> Result<CompositorState, String> {
        let list = parse("workspaces", workspaces)?;
        let list = list.as_array().ok_or_else(|| "the sway workspaces reply is not a list".to_string())?;
        let found = windows(&parse("tree", tree)?);
        if let Some(w) = found.iter().find(|w| w.focused) {
            self.focus(w.id);
        }
        let present: HashSet<u64> = found.iter().map(|w| w.id).collect();
        self.mru.retain(|id| present.contains(id));
        let mut counts: HashMap<&str, u16> = HashMap::new();
        for w in &found {
            let n = counts.entry(w.workspace.as_str()).or_default();
            *n = n.saturating_add(1);
        }
        let workspaces = list
            .iter()
            .filter(|w| text(w, "name") != Some(SCRATCHPAD))
            .take(MAX_WORKSPACES)
            .map(|w| {
                let name = text(w, "name").unwrap_or("");
                let num = w.get("num").and_then(Value::as_i64).unwrap_or(-1);
                Workspace {
                    name: clean(name),
                    // `alpheus-wm workspace` takes both under Sway; the raw name, so that it finds it.
                    reference: if num >= 0 { num.to_string() } else { format!("name:{name}") },
                    output: clean(text(w, "output").unwrap_or("")),
                    windows: counts.get(name).copied().unwrap_or(0),
                    urgent: flag(w, "urgent"),
                    visible: flag(w, "visible"),
                    focused: flag(w, "focused"),
                }
            })
            .collect();
        let window = found.iter().find(|w| w.focused).map(|w| Window { class: w.class.clone(), title: w.title.clone() });
        let toplevels = self
            .order(&found)
            .into_iter()
            .map(|w| Toplevel {
                selector: format!("id:{}", w.id),
                class: w.class.clone(),
                title: w.title.clone(),
                workspace: clean(&w.workspace),
                focused: w.focused,
                pid: w.pid,
            })
            .collect();
        Ok(CompositorState { workspaces, window, toplevels, layout: self.layout.clone(), mode: self.mode.clone(), ..Default::default() })
    }

    /// Hyprland's order: the previous window first, older ones next, windows never seen focused
    /// after them (in the walk's order, the `focus` arrays'), the newest (focused, or the most
    /// recent while nothing is) last. With no history, the walk's first is the newest.
    fn order<'a>(&self, found: &'a [Found]) -> Vec<&'a Found> {
        let by_id: HashMap<u64, &Found> = found.iter().map(|w| (w.id, w)).collect();
        let mut recent: Vec<&Found> = self.mru.iter().filter_map(|id| by_id.get(id).copied()).collect();
        let newest = recent.pop().or_else(|| found.first());
        let ranked: HashSet<u64> = recent.iter().map(|w| w.id).chain(newest.map(|w| w.id)).collect();
        recent.iter().rev().copied().chain(found.iter().filter(|w| !ranked.contains(&w.id))).chain(newest).collect()
    }
}

/// `T` from `bytes`; nested past MAX_NESTING or unreadable: None (refused before serde_json
/// recurses).
fn read<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Option<T> {
    if too_deep(bytes) {
        return None;
    }
    serde_json::from_slice(bytes).ok()
}

/// One snapshot alone, with no focus history: the order of the `focus` arrays.
pub fn state(workspaces: &[u8], tree: &[u8]) -> Result<CompositorState, String> {
    Model::default().state(workspaces, tree)
}
