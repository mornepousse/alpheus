//! The windows of Sway's tree, walked without recursion, and the readers of a node's fields.

use super::{MAX_DEPTH, MAX_WINDOWS, SCRATCH_OUTPUT, SCRATCHPAD};
use crate::state::nesting::{MAX_NESTING, too_deep};
use alpheus_base::text::clean;
use serde_json::Value;

/// A window of the tree: a node with a `pid`.
pub(in crate::models) struct Found {
    pub(in crate::models) id: u64,
    pub(in crate::models) class: String,
    pub(in crate::models) title: String,
    /// The enclosing workspace's raw name (the counts' key).
    pub(in crate::models) workspace: String,
    pub(in crate::models) focused: bool,
    pub(in crate::models) pid: Option<u32>,
}

/// Lossy: a badly encoded title must not make the whole state unreadable. A reply nested past
/// MAX_NESTING is unreadable, refused before serde_json recurses into it. The error names
/// serde's class and place only, never its text (which may quote a title: no titles in the log).
pub(super) fn parse(what: &str, bytes: &[u8]) -> Result<Value, String> {
    if too_deep(bytes) {
        return Err(format!("unreadable sway {what}: nested past {MAX_NESTING} levels"));
    }
    serde_json::from_str(&String::from_utf8_lossy(bytes))
        .map_err(|e| format!("unreadable sway {what}: {:?} at line {} column {}", e.classify(), e.line(), e.column()))
}

pub(super) fn text<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

pub(super) fn flag(v: &Value, key: &str) -> bool {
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

/// The tree's windows, most recently focused first: never the scratchpad's, at most MAX_WINDOWS,
/// nothing below MAX_DEPTH. An explicit stack, never recursion (the compositor thread's stack is
/// 256 KiB).
pub(in crate::models) fn windows(tree: &Value) -> Vec<Found> {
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
