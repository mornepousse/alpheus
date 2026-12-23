//! Sway (1.12), pure parsing (no I/O here, see sources::sway): the replies to GET_WORKSPACES and
//! GET_TREE, both read again after each burst of events. Workspaces in GET_WORKSPACES' order; the
//! window counts, the focused window and the launcher's list from the tree, walked without
//! recursion (bounded depth) along each container's `focus` array, most recent first. The
//! scratchpad (`__i3` output, `__i3_scratch` workspace) is skipped. `Model` keeps one focus
//! history across workspaces (Sway's arrays are per container) for the launcher's order and,
//! with `Model::keyboard(true)` only, the keyboard layout (GET_INPUTS once, then the `input`
//! events) and the bind mode (the `mode` events: none before the first).

use super::{CompositorState, MAX_NESTING, Toplevel, Window, Workspace, too_deep};
use alpheus_base::text::clean;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

/// Bounds: what is past them is dropped, never an error.
pub const MAX_WORKSPACES: usize = 64;
pub const MAX_WINDOWS: usize = 512;
pub const MAX_DEPTH: usize = 64;
const SCRATCHPAD: &str = "__i3_scratch";
const SCRATCH_OUTPUT: &str = "__i3";

/// Lossy: a badly encoded title must not make the whole state unreadable. A reply nested past
/// MAX_NESTING is unreadable, refused before serde_json recurses into it. The error names
/// serde's class and place only, never its text (which may quote a title: no titles in the log).
fn parse(what: &str, bytes: &[u8]) -> Result<Value, String> {
    if too_deep(bytes) {
        return Err(format!("unreadable sway {what}: nested past {MAX_NESTING} levels"));
    }
    serde_json::from_str(&String::from_utf8_lossy(bytes))
        .map_err(|e| format!("unreadable sway {what}: {:?} at line {} column {}", e.classify(), e.line(), e.column()))
}

fn text<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

fn flag(v: &Value, key: &str) -> bool {
    v.get(key).and_then(Value::as_bool).unwrap_or(false)
}

/// app_id (Wayland), else the X11 class (Xwayland), cleaned.
fn class_of(node: &Value) -> String {
    let id = text(node, "app_id").or_else(|| node.get("window_properties").and_then(|p| text(p, "class")));
    clean(id.unwrap_or(""))
}

/// `nodes` then `floating_nodes`, ordered by the node's `focus` array (ids, most recent first);
/// children it does not name follow, in tree order (a stable sort).
fn by_focus(node: &Value) -> Vec<&Value> {
    let mut children: Vec<&Value> =
        ["nodes", "floating_nodes"].iter().filter_map(|k| node.get(*k).and_then(Value::as_array)).flatten().collect();
    let focus: Vec<u64> =
        node.get("focus").and_then(Value::as_array).map(|f| f.iter().filter_map(Value::as_u64).collect()).unwrap_or_default();
    children.sort_by_key(|c| c.get("id").and_then(Value::as_u64).and_then(|id| focus.iter().position(|f| *f == id)).unwrap_or(usize::MAX));
    children
}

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

/// The tree's windows, most recently focused first: never the scratchpad's, at most MAX_WINDOWS,
/// nothing below MAX_DEPTH. An explicit stack, never recursion (the compositor thread's stack is
/// 256 KiB).
fn windows(tree: &Value) -> Vec<Found> {
    let mut out = Vec::new();
    let mut stack: Vec<(&Value, usize, String)> = vec![(tree, 0, String::new())];
    while let Some((node, depth, workspace)) = stack.pop() {
        if out.len() >= MAX_WINDOWS {
            break;
        }
        let kind = text(node, "type").unwrap_or("");
        let name = text(node, "name").unwrap_or("");
        if (kind == "output" && name == SCRATCH_OUTPUT) || (kind == "workspace" && name == SCRATCHPAD) {
            continue;
        }
        if node.get("pid").is_some_and(|p| !p.is_null()) {
            out.push(Found {
                id: node.get("id").and_then(Value::as_u64).unwrap_or(0),
                class: class_of(node),
                title: clean(name),
                workspace,
                focused: flag(node, "focused"),
                pid: node.get("pid").and_then(Value::as_u64).and_then(|p| u32::try_from(p).ok()),
            });
            continue;
        }
        if depth >= MAX_DEPTH {
            continue;
        }
        let workspace = if kind == "workspace" { name.to_string() } else { workspace };
        // Reversed onto the stack: the most recently focused child comes off first.
        for child in by_focus(node).into_iter().rev() {
            stack.push((child, depth + 1, workspace.clone()));
        }
    }
    out
}

/// One snapshot alone, with no focus history: the order of the `focus` arrays.
pub fn state(workspaces: &[u8], tree: &[u8]) -> Result<CompositorState, String> {
    Model::default().state(workspaces, tree)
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

/// `T` from `bytes`; nested past MAX_NESTING or unreadable: None (refused before serde_json
/// recurses).
fn read<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Option<T> {
    if too_deep(bytes) {
        return None;
    }
    serde_json::from_slice(bytes).ok()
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

#[cfg(test)]
mod tests {
    use super::*;

    const WORKSPACES: &[u8] = include_bytes!("../../tests/fixtures/sway-workspaces.json");
    const TREE: &[u8] = include_bytes!("../../tests/fixtures/sway-tree.json");

    /// (name, reference, output, windows, urgent, visible, focused) of each workspace.
    fn summary(e: &CompositorState) -> Vec<(String, String, String, u16, bool, bool, bool)> {
        e.workspaces
            .iter()
            .map(|w| (w.name.clone(), w.reference.clone(), w.output.clone(), w.windows, w.urgent, w.visible, w.focused))
            .collect()
    }

    fn w(name: &str, reference: &str, output: &str, n: u16, u: bool, v: bool, fo: bool) -> (String, String, String, u16, bool, bool, bool) {
        (name.into(), reference.into(), output.into(), n, u, v, fo)
    }

    /// (class, title, workspace, focused) of each toplevel, the selector aside (ids vary per run).
    fn toplevels(e: &CompositorState) -> Vec<(String, String, String, bool)> {
        e.toplevels.iter().map(|t| (t.class.clone(), t.title.clone(), t.workspace.clone(), t.focused)).collect()
    }

    fn t(class: &str, title: &str, workspace: &str, focused: bool) -> (String, String, String, bool) {
        (class.into(), title.into(), workspace.into(), focused)
    }

    fn tree_with(edit: impl Fn(&mut Value)) -> Vec<u8> {
        let mut v: Value = serde_json::from_slice(TREE).unwrap();
        edit(&mut v);
        serde_json::to_vec(&v).unwrap()
    }

    /// The node whose app_id is `app_id`, for editing (test only: recursion is fine here).
    fn node<'a>(v: &'a mut Value, app_id: &str) -> Option<&'a mut Value> {
        if v.get("app_id").and_then(Value::as_str) == Some(app_id) {
            return Some(v);
        }
        v.as_object_mut()?
            .iter_mut()
            .filter(|(k, _)| *k == "nodes" || *k == "floating_nodes")
            .filter_map(|(_, children)| children.as_array_mut())
            .flatten()
            .find_map(|c| node(c, app_id))
    }

    /// The window's process id, from the node's `pid`: what tells our terminal's window from another's.
    #[test]
    fn a_toplevel_carries_its_pid() {
        let e = state(WORKSPACES, TREE).unwrap();
        assert!(e.toplevels.iter().all(|t| t.pid == Some(1_335_326)), "{:?}", e.toplevels);
        let tree = tree_with(|v| node(v, "fixture-a").unwrap()["pid"] = 4242.into());
        let e = state(WORKSPACES, &tree).unwrap();
        assert_eq!(e.toplevels.iter().find(|t| t.class == "fixture-a").map(|t| t.pid), Some(Some(4242)));
    }

    /// GET_WORKSPACES' order; num, or name:<name>; counts from the tree (floating
    /// included); the scratchpad never listed.
    #[test]
    fn workspaces_and_window_counts_from_the_captured_session() {
        let e = state(WORKSPACES, TREE).unwrap();
        assert_eq!(
            summary(&e),
            [
                w("1", "1", "HEADLESS-2", 2, false, true, true),
                w("music", "name:music", "HEADLESS-2", 1, true, false, false),
                w("2", "2", "HEADLESS-1", 0, false, true, false),
            ]
        );
        assert_eq!(e.focused_output(), Some("HEADLESS-2"), "the headless sway focuses its last output");
    }

    #[test]
    fn the_focused_window_wayland_and_xwayland() {
        let e = state(WORKSPACES, TREE).unwrap();
        assert_eq!(e.window, Some(Window { class: "fixture-a".into(), title: "Fixture A".into() }));
        let x = tree_with(|v| {
            let n = node(v, "fixture-a").unwrap();
            n["app_id"] = Value::Null;
            n["shell"] = "xwayland".into();
            n["window_properties"] = serde_json::json!({"class": "XFixture", "instance": "xfixture", "title": "Fixture A"});
        });
        assert_eq!(state(WORKSPACES, &x).unwrap().window, Some(Window { class: "XFixture".into(), title: "Fixture A".into() }));
        let none = tree_with(|v| node(v, "fixture-a").unwrap()["focused"] = false.into());
        assert_eq!(state(WORKSPACES, &none).unwrap().window, None, "no focused node with a pid: no window");
    }

    /// The `focus` arrays from the root, most recent first, the first moved
    /// to the end (Hyprland's order: previous first, focused last); the scratchpad's d nowhere.
    #[test]
    fn toplevels_follow_the_focus_arrays_focused_last() {
        let e = state(WORKSPACES, TREE).unwrap();
        assert_eq!(
            toplevels(&e),
            [t("fixture-b", "Fixture B", "1", false), t("fixture-c", "Fixture C", "music", false), t("fixture-a", "Fixture A", "1", true)]
        );
        for top in &e.toplevels {
            let id = top.selector.strip_prefix("id:").and_then(|n| n.parse::<u64>().ok());
            assert!(id.is_some_and(|n| n > 0), "{}", top.selector);
        }
        let tree = br#"{"id":1,"type":"root","name":"root","focus":[2],"nodes":[{"id":2,"type":"output","name":"HEADLESS-1","focus":[3],"nodes":[{"id":3,"type":"workspace","name":"1","focus":[12,10,11],"nodes":[{"id":10,"type":"con","name":"ten","pid":1,"app_id":"a","focused":false,"nodes":[]},{"id":11,"type":"con","name":"eleven","pid":1,"app_id":"b","focused":false,"nodes":[]}],"floating_nodes":[{"id":12,"type":"floating_con","name":"twelve","pid":1,"app_id":"c","focused":true,"nodes":[]}]}]}]}"#;
        let ws = br#"[{"num":1,"name":"1","output":"HEADLESS-1","visible":true,"focused":true,"urgent":false}]"#;
        let e = state(ws, tree).unwrap();
        assert_eq!(
            e.toplevels.iter().map(|t| t.selector.as_str()).collect::<Vec<_>>(),
            ["id:10", "id:11", "id:12"],
            "focus [12, 10, 11]: 10 previous first, 12 focused last"
        );
        assert_eq!(e.workspaces[0].windows, 3, "the floating window counted");
    }

    /// The launcher (a layer surface) holds the keyboard: no node focused; the
    /// most recently focused window, first in its `focus` array, stays last.
    #[test]
    fn with_no_focused_window_the_most_recent_stays_last() {
        let none = tree_with(|v| node(v, "fixture-a").unwrap()["focused"] = false.into());
        let e = state(WORKSPACES, &none).unwrap();
        assert_eq!(e.toplevels.last().map(|t| t.title.as_str()), Some("Fixture A"));
        assert!(!e.toplevels.iter().any(|t| t.focused));
    }

    /// Two workspaces: A (10) on 1, B (20) and C (21) on 2, `focused` flagged.
    fn two_workspaces(focused: u64) -> String {
        let con = |id: u64, name: &str| {
            format!(r#"{{"id":{id},"type":"con","name":"{name}","pid":1,"app_id":"{name}","focused":{},"nodes":[]}}"#, id == focused)
        };
        format!(
            r#"{{"id":1,"type":"root","name":"root","focus":[2],"nodes":[{{"id":2,"type":"output","name":"HEADLESS-1","focus":[4,3],"nodes":[{{"id":3,"type":"workspace","name":"1","focus":[10],"nodes":[{a}]}},{{"id":4,"type":"workspace","name":"2","focus":[21,20],"nodes":[{b},{c}]}}]}}]}}"#,
            a = con(10, "a"),
            b = con(20, "b"),
            c = con(21, "c")
        )
    }

    /// A window event as sway sends it (the container trimmed).
    fn focus_event(id: u64) -> String {
        format!(r#"{{"change":"focus","container":{{"id":{id},"type":"con","nodes":[]}}}}"#)
    }

    /// One most-recent order across workspaces, fed by the focus events. Focus B
    /// (workspace 2), A (1), C (2): A, the previous window, first; B; C focused last. The per-
    /// container `focus` arrays alone would give B, A, C.
    #[test]
    fn toplevels_follow_one_global_focus_history() {
        let ws =
            br#"[{"num":1,"name":"1","output":"HEADLESS-1"},{"num":2,"name":"2","output":"HEADLESS-1","focused":true,"visible":true}]"#;
        let order = |e: &CompositorState| e.toplevels.iter().map(|t| t.selector.clone()).collect::<Vec<_>>();
        assert_eq!(order(&state(ws, two_workspaces(21).as_bytes()).unwrap()), ["id:20", "id:10", "id:21"], "no history: the arrays");
        let mut m = Model::default();
        for id in [20, 10, 21] {
            m.event(focus_event(id).as_bytes());
        }
        m.event(br#"{"change":"title","container":{"id":10}}"#);
        assert_eq!(order(&m.state(ws, two_workspaces(21).as_bytes()).unwrap()), ["id:10", "id:20", "id:21"]);
        // A burst read once: B then A focused, only the last tree read.
        m.event(focus_event(20).as_bytes());
        m.event(focus_event(10).as_bytes());
        assert_eq!(order(&m.state(ws, two_workspaces(10).as_bytes()).unwrap()), ["id:20", "id:21", "id:10"]);
        // B closed: dropped from the history; an unreadable event changes nothing.
        let without_b =
            two_workspaces(10).replace(r#"{"id":20,"type":"con","name":"b","pid":1,"app_id":"b","focused":false,"nodes":[]},"#, "");
        m.event(b"not json");
        assert_eq!(order(&m.state(ws, without_b.as_bytes()).unwrap()), ["id:21", "id:10"]);
        assert_eq!(m.mru, [21, 10], "the history holds only windows of the last tree");
        // A focus the tree never had (a window already gone) is not kept either.
        m.event(focus_event(99).as_bytes());
        m.state(ws, without_b.as_bytes()).unwrap();
        assert_eq!(m.mru, [21, 10]);
    }

    /// The history is capped like the windows read (MAX_WINDOWS), oldest dropped first.
    #[test]
    fn the_focus_history_is_bounded() {
        let mut m = Model::default();
        for id in 0..(MAX_WINDOWS as u64 + 50) {
            m.event(focus_event(id).as_bytes());
        }
        assert_eq!(m.mru.len(), MAX_WINDOWS);
        assert_eq!(m.mru.first(), Some(&50));
    }

    #[test]
    fn the_scratchpad_is_never_listed() {
        let e = state(WORKSPACES, TREE).unwrap();
        assert!(!e.toplevels.iter().any(|t| t.class == "fixture-d"), "d is in the scratchpad");
        let ws = br#"[{"num":-1,"name":"__i3_scratch","output":"__i3","visible":false,"focused":false,"urgent":false},{"num":1,"name":"1","output":"HEADLESS-1","visible":true,"focused":true,"urgent":false}]"#;
        assert_eq!(state(ws, TREE).unwrap().workspaces.iter().map(|w| w.name.as_str()).collect::<Vec<_>>(), ["1"]);
    }

    /// A named workspace is `name:<the raw name>`, one argv element; a numbered
    /// one (`2: mail`) its number; the shown name cleaned.
    #[test]
    fn named_workspaces_are_referenced_by_name() {
        let ws = format!(
            r#"[{{"num":-1,"name":"web; $(x) \"q\"","output":"HEADLESS-1","visible":true,"focused":true,"urgent":false}},{{"num":2,"name":"2: mail","output":"HEADLESS-1","visible":false,"focused":false,"urgent":false}},{{"num":0,"name":"0","output":"HEADLESS-1"}},{{"name":"bidi{rlo}evil","output":"HEADLESS-1"}}]"#,
            rlo = '\u{202e}'
        );
        let e = state(ws.as_bytes(), br#"{"id":1,"type":"root","nodes":[]}"#).unwrap();
        assert_eq!(
            e.workspaces.iter().map(|w| (w.name.as_str(), w.reference.as_str())).collect::<Vec<_>>(),
            [("web; $(x) \"q\"", "name:web; $(x) \"q\""), ("2: mail", "2"), ("0", "0"), ("bidievil", "name:bidi\u{202e}evil")],
            "num ≥ 0: the number; num absent or negative: name:<raw>; shown names cleaned"
        );
        assert!(e.workspaces.iter().all(|w| !w.visible || w.name.starts_with("web")), "absent flags: false");
    }

    /// Bounds: 64 workspaces, 512 windows; labels cleaned and capped.
    #[test]
    fn bounds_and_labels() {
        let ws: Vec<String> = (1..=100).map(|n| format!(r#"{{"num":{n},"name":"{n}","output":"HEADLESS-1"}}"#)).collect();
        let windows: Vec<String> =
            (1..=600).map(|n| format!(r#"{{"id":{n},"type":"con","name":"w{n}","pid":1,"app_id":"a","nodes":[]}}"#)).collect();
        let tree = format!(
            r#"{{"id":100000,"type":"root","nodes":[{{"id":100001,"type":"output","name":"HEADLESS-1","nodes":[{{"id":100002,"type":"workspace","name":"1","nodes":[{}]}}]}}]}}"#,
            windows.join(",")
        );
        let e = state(format!("[{}]", ws.join(",")).as_bytes(), tree.as_bytes()).unwrap();
        assert_eq!(e.workspaces.len(), MAX_WORKSPACES);
        assert_eq!(e.toplevels.len(), MAX_WINDOWS);
        assert_eq!(e.workspaces[0].windows, MAX_WINDOWS as u16, "counted among the windows kept");
        let long = tree_with(|v| node(v, "fixture-a").unwrap()["name"] = format!("{}\u{7}{}", "x".repeat(100), "y".repeat(900)).into());
        let title = state(WORKSPACES, &long).unwrap().window.unwrap().title;
        assert_eq!(title.chars().count(), alpheus_base::text::MAX_TEXT);
        assert!(!title.contains('\u{7}'));
    }

    /// root → output → workspace → (depth − 3) split containers → one window at `depth`.
    fn chain(depth: usize) -> String {
        let mut s = String::from(r#"{"id":99999,"type":"con","name":"deep","pid":1,"app_id":"deep","focused":true,"nodes":[]}"#);
        for i in 0..depth.saturating_sub(3) {
            s = format!(r#"{{"id":{i},"type":"con","name":null,"nodes":[{s}]}}"#);
        }
        format!(
            r#"{{"id":100000,"type":"root","name":"root","nodes":[{{"id":100001,"type":"output","name":"HEADLESS-1","nodes":[{{"id":100002,"type":"workspace","name":"1","nodes":[{s}]}}]}}]}}"#
        )
    }

    /// Parsed on a thread with the compositor thread's 256 KiB stack:
    /// 43 containers deep (88 levels of JSON) still finds its window; 70 deep is past
    /// MAX_NESTING, refused before serde_json recurses (in a debug build its recursion to its own
    /// 128-level limit overflows 256 KiB); never a stack overflow.
    #[test]
    fn a_deep_tree_neither_overflows_nor_loses_its_window() {
        let ws = br#"[{"num":1,"name":"1","output":"HEADLESS-1","visible":true,"focused":true}]"#;
        let h = std::thread::Builder::new()
            .stack_size(256 * 1024)
            .spawn(move || {
                let found = state(ws, chain(43).as_bytes()).map(|e| e.window.map(|w| w.title));
                let refused = state(ws, chain(70).as_bytes()).err();
                let pathological = state(ws, chain(1000).as_bytes()).err();
                (found, refused, pathological)
            })
            .unwrap();
        let (found, refused, pathological) = h.join().expect("no stack overflow on a 256 KiB stack");
        assert_eq!(found, Ok(Some("deep".to_string())));
        assert_eq!(refused.as_deref(), Some("unreadable sway tree: nested past 90 levels"));
        assert_eq!(pathological.as_deref(), Some("unreadable sway tree: nested past 90 levels"));
    }

    /// Uses at least `kib` KiB of stack, then runs `f`: the frames above `state` on the
    /// compositor thread (the source's session and its supervisor), modelled with margin.
    fn with_reserve<R>(kib: usize, f: &dyn Fn() -> R) -> R {
        let buf = [0u8; 1024];
        std::hint::black_box(&buf);
        if kib == 0 { f() } else { with_reserve(kib - 1, f) }
    }

    /// At the bound itself: replies nested exactly MAX_NESTING levels, in the
    /// shapes that cost serde_json the most stack per level (objects of several keys, and sway's
    /// own object/`nodes` alternation), parsed and dropped on a 256 KiB thread after a 24 KiB
    /// reserve, in a debug build too. A limit too high for this stack aborts here.
    #[test]
    fn a_reply_at_max_nesting_parses_on_the_compositor_stack() {
        let mut objects = String::from("0");
        for _ in 0..MAX_NESTING {
            objects = format!(r#"{{"p0":0,"p1":"x","p2":null,"z":{objects}}}"#);
        }
        let sway = chain((MAX_NESTING - 2) / 2);
        let ws = br#"[{"num":1,"name":"1","output":"HEADLESS-1","visible":true,"focused":true}]"#;
        let h = std::thread::Builder::new()
            .stack_size(256 * 1024)
            .spawn(move || {
                with_reserve(24, &|| {
                    let objects = state(ws, objects.as_bytes()).map(|e| e.toplevels.len());
                    let sway = state(ws, sway.as_bytes()).map(|e| e.window.map(|w| w.title));
                    (objects, sway)
                })
            })
            .unwrap();
        let (objects, sway) = h.join().expect("no stack overflow at MAX_NESTING on a 256 KiB stack");
        assert_eq!(objects, Ok(0), "read, not refused");
        assert_eq!(sway, Ok(Some("deep".to_string())), "read, not refused");
    }

    /// root → output → workspace → splits → one window at `depth` (the root at 0), as a Value: a
    /// window past MAX_DEPTH only exists past serde_json's nesting limit, so the walk's own bound
    /// is reached this way. Built and taken apart without recursion.
    fn deep_value(depth: usize) -> Value {
        let mut v = serde_json::json!({"id": 99999, "type": "con", "name": "deep", "pid": 1, "app_id": "deep", "nodes": []});
        for i in 0..depth.saturating_sub(3) {
            v = serde_json::json!({"id": i, "type": "con", "name": null, "nodes": [v]});
        }
        serde_json::json!({"id": 100000, "type": "root", "name": "root", "nodes": [
            {"id": 100001, "type": "output", "name": "HEADLESS-1", "nodes": [
                {"id": 100002, "type": "workspace", "name": "1", "nodes": [v]}]}]})
    }

    /// Drops a single-child chain from the top, one level at a time (a recursive drop of a deep
    /// chain could exhaust a small stack).
    fn take_apart(mut v: Value) {
        while let Some(child) = v.get_mut("nodes").and_then(Value::as_array_mut).and_then(Vec::pop) {
            v = child;
        }
    }

    /// Nodes deeper than MAX_DEPTH are ignored, never a crash.
    #[test]
    fn the_walk_stops_at_max_depth() {
        let found = |depth: usize| {
            let v = deep_value(depth);
            let titles: Vec<String> = windows(&v).into_iter().map(|w| w.title).collect();
            take_apart(v);
            titles
        };
        assert_eq!(found(MAX_DEPTH), ["deep"], "a window at MAX_DEPTH is found");
        assert!(found(MAX_DEPTH + 1).is_empty(), "one level deeper: ignored");
        assert!(found(200).is_empty());
    }

    const INPUTS: &[u8] = include_bytes!("../../tests/fixtures/sway-inputs.json");
    const INPUT_EVENT: &[u8] = include_bytes!("../../tests/fixtures/sway-event-input-xkb-layout.json");
    const MODE_EVENT: &[u8] = include_bytes!("../../tests/fixtures/sway-event-mode.json");

    /// (layout, mode) of the state `m` gives for the captured session.
    fn keys(m: &mut Model) -> (Option<String>, Option<String>) {
        let e = m.state(WORKSPACES, TREE).unwrap();
        (e.layout, e.mode)
    }

    fn named(layout: Option<&str>, mode: Option<&str>) -> (Option<String>, Option<String>) {
        (layout.map(str::to_string), mode.map(str::to_string))
    }

    /// The headless Sway's GET_INPUTS: wtype's keyboard (no layout name) first, the two-layout
    /// keyboard next, a pointer: the first keyboard with a name gives the layout.
    #[test]
    fn sway_get_inputs_picks_the_first_keyboards_active_name() {
        let mut m = Model::keyboard(true);
        m.inputs(INPUTS);
        assert_eq!(keys(&mut m), named(Some("English (US)"), None));
        let pointer_first = br#"[{"type":"pointer","xkb_active_layout_name":"Pointer"},{"type":"keyboard","xkb_active_layout_name":"French"},{"type":"keyboard","xkb_active_layout_name":"German"}]"#;
        m.inputs(pointer_first);
        assert_eq!(keys(&mut m).0.as_deref(), Some("French"), "never a pointer's, the first keyboard's");
    }

    /// The event carries the keyboard's new active layout: the last keyboard that changed wins.
    #[test]
    fn sway_input_xkb_layout_event_changes_the_layout() {
        let mut m = Model::keyboard(true);
        m.inputs(INPUTS);
        m.input_event(INPUT_EVENT);
        assert_eq!(keys(&mut m).0.as_deref(), Some("French"));
        m.input_event(br#"{"change":"xkb_keymap","input":{"type":"keyboard","xkb_active_layout_name":"German"}}"#);
        assert_eq!(keys(&mut m).0.as_deref(), Some("German"), "a new keymap names its layout too");
        // A BEL, escaped as JSON escapes it.
        let name = format!("{}\\u0007{}", "x".repeat(100), "y".repeat(900));
        m.input_event(format!(r#"{{"change":"xkb_layout","input":{{"type":"keyboard","xkb_active_layout_name":"{name}"}}}}"#).as_bytes());
        let layout = keys(&mut m).0.unwrap();
        assert_eq!(layout.chars().count(), alpheus_base::text::MAX_TEXT, "cleaned and capped");
        assert!(!layout.contains('\u{7}'));
    }

    #[test]
    fn sway_input_removed_or_a_pointer_event_changes_nothing() {
        let mut m = Model::keyboard(true);
        m.inputs(INPUTS);
        for event in [
            br#"{"change":"removed","input":{"type":"keyboard","xkb_active_layout_name":"French"}}"#.as_slice(),
            br#"{"change":"added","input":{"type":"keyboard","xkb_active_layout_name":"French"}}"#,
            br#"{"change":"xkb_layout","input":{"type":"pointer","xkb_active_layout_name":"French"}}"#,
            br#"{"change":"xkb_layout","input":{"type":"keyboard","xkb_active_layout_name":null}}"#,
            br#"{"change":"xkb_layout","input":{"type":"keyboard","xkb_active_layout_name":""}}"#,
            br#"{"change":"libinput_config","input":{"type":"pointer"}}"#,
        ] {
            m.input_event(event);
            assert_eq!(keys(&mut m).0.as_deref(), Some("English (US)"), "{}", String::from_utf8_lossy(event));
        }
    }

    #[test]
    fn sway_mode_event_names_the_mode() {
        let mut m = Model::keyboard(true);
        m.mode_event(MODE_EVENT);
        assert_eq!(keys(&mut m), named(None, Some("resize")));
        m.mode_event(br#"{"change":"default","pango_markup":false}"#);
        assert_eq!(keys(&mut m).1.as_deref(), Some("default"), "the segment hides it, the state says it");
        m.mode_event(br#"{"change":"","pango_markup":false}"#);
        assert_eq!(keys(&mut m).1.as_deref(), Some("default"), "an empty name changes nothing");
    }

    /// Sway gives no mode at start (GET_INPUTS and the tree carry none): no mode until the first
    /// `mode` event.
    #[test]
    fn sway_no_mode_before_the_first_mode_event() {
        let mut m = Model::keyboard(true);
        m.inputs(INPUTS);
        m.input_event(INPUT_EVENT);
        assert_eq!(keys(&mut m), named(Some("French"), None));
    }

    /// Without the keyboard the model reads none of it: the state never carries a layout or a mode.
    #[test]
    fn sway_keyboard_fields_stay_none_without_keyboard() {
        for mut m in [Model::default(), Model::keyboard(false)] {
            m.inputs(INPUTS);
            m.input_event(INPUT_EVENT);
            m.mode_event(MODE_EVENT);
            assert_eq!(keys(&mut m), (None, None));
        }
    }

    /// An unreadable reply or event, or one nested past MAX_NESTING, changes nothing and is never
    /// an error.
    #[test]
    fn sway_inputs_unreadable_or_too_deep_changes_nothing() {
        let mut deep = String::from("0");
        for _ in 0..=MAX_NESTING {
            deep = format!("[{deep}]");
        }
        let mut m = Model::keyboard(true);
        m.inputs(INPUTS);
        m.mode_event(MODE_EVENT);
        for bad in [b"not json".as_slice(), b"{", b"{}", b"[]", deep.as_bytes(), &[0xff, 0xfe]] {
            m.inputs(bad);
            m.input_event(bad);
            m.mode_event(bad);
            assert_eq!(keys(&mut m), named(Some("English (US)"), Some("resize")), "{}", String::from_utf8_lossy(bad));
        }
        let deep_keyboard =
            format!(r#"{{"change":"xkb_layout","input":{{"type":"keyboard","xkb_active_layout_name":"French","x":{deep}}}}}"#);
        m.input_event(deep_keyboard.as_bytes());
        assert_eq!(keys(&mut m).0.as_deref(), Some("English (US)"), "refused before serde_json recurses");
    }

    #[test]
    fn unreadable_replies_are_errors() {
        assert!(state(b"not json", TREE).unwrap_err().contains("unreadable sway workspaces"));
        assert_eq!(
            state(WORKSPACES, b"{").unwrap_err(),
            "unreadable sway tree: Eof at line 1 column 1",
            "serde's class and place, never its text"
        );
        assert!(state(b"{\"success\":true}", TREE).unwrap_err().contains("not a list"));
        let latin1 = [b"[{\"num\":1,\"name\":\"caf".as_slice(), &[0xe9], b"\",\"output\":\"HEADLESS-1\"}]"].concat();
        assert_eq!(state(&latin1, TREE).unwrap().workspaces[0].name, "caf\u{fffd}", "lossy, never refused");
    }
}
