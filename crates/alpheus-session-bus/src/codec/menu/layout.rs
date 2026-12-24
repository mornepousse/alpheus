//! `Layout`, a menu as an application sent it: its revision and its tree, bounded while decoding.

use crate::wire::names::{MAX_MENU_DEPTH, MAX_MENU_ENTRIES};

use crate::wire::call::call_error::CallError;

use alpheus_sources_dbus::wire::dbusrs_bus::replies::sig;
use dbus::arg::{ArgType, Iter};

use crate::codec::values::{bad, read};

use crate::codec::menu::menu_props::{MenuProps, menu_props};

use crate::codec::menu::menu_node::MenuNode;

/// One menu's tree, bounded: at most MAX_MENU_ENTRIES nodes (root excluded), depth ≤ MAX_MENU_DEPTH.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub revision: u32,
    pub root: MenuNode,
}

impl Layout {
    pub fn node(&self, id: i32) -> Option<&MenuNode> {
        self.root.find(id)
    }

    /// Replaces the children (and props) of the node `node.id` with `node`'s — a submenu fetched or a
    /// LayoutUpdated re-read — keeping the bounds; false when `node.id` is unknown. A descendant that
    /// comes back announced as a submenu but without children (a depth-1 re-read) keeps the children
    /// fetched before under the same id.
    pub fn graft(&mut self, node: MenuNode) -> bool {
        let Some(target) = self.root.find_mut(node.id) else { return false };
        let before = std::mem::replace(target, node);
        target.carry_over(before.children);
        let mut budget = MAX_MENU_ENTRIES;
        self.root.bound(0, &mut budget);
        true
    }

    /// ItemsPropertiesUpdated, in place.
    pub fn patch(&mut self, updated: &[(i32, MenuProps)], removed: &[(i32, Vec<String>)]) {
        for (id, props) in updated {
            if let Some(n) = self.root.find_mut(*id) {
                n.props.merge(props);
            }
        }
        for (id, names) in removed {
            if let Some(n) = self.root.find_mut(*id) {
                n.props.reset(names);
            }
        }
    }

    /// Nodes, root excluded.
    pub fn len(&self) -> usize {
        self.root.count()
    }

    pub fn is_empty(&self) -> bool {
        self.root.children.is_empty()
    }

    pub fn depth(&self) -> usize {
        self.root.levels()
    }
}

/// `GetLayout`'s reply: `u(ia{sv}av)`.
pub(in crate::codec) fn layout(it: &mut Iter<'_>) -> Result<Layout, CallError> {
    let revision = read::<u32>(it, "GetLayout revision")?;
    if sig(it).as_deref() != Some("(ia{sv}av)") {
        return Err(bad(format!("GetLayout: {:?}", sig(it))));
    }
    let mut budget = MAX_MENU_ENTRIES;
    let root = node(it, 0, &mut budget).ok_or_else(|| bad("GetLayout: the root does not parse"))?;
    Ok(Layout { revision, root })
}

/// One `(ia{sv}av)` at `it`, `depth` levels below the root, taking at most
/// `budget` descendants: a 10,000-node reply allocates MAX_MENU_ENTRIES.
fn node(it: &mut Iter<'_>, depth: usize, budget: &mut usize) -> Option<MenuNode> {
    let mut fields = it.recurse(ArgType::Struct)?;
    let id = fields.read::<i32>().ok()?;
    let props = menu_props(&mut fields)?;
    fields.next();
    let mut children = Vec::new();
    if depth < MAX_MENU_DEPTH
        && sig(&mut fields).as_deref() == Some("av")
        && let Some(mut a) = fields.recurse(ArgType::Array)
    {
        while *budget > 0
            && let Some(mut v) = a.recurse(ArgType::Variant)
        {
            if sig(&mut v).as_deref() == Some("(ia{sv}av)") {
                *budget -= 1;
                if let Some(child) = node(&mut v, depth + 1, budget) {
                    children.push(child);
                }
            }
            a.next();
        }
    }
    Some(MenuNode { id, props, children })
}
