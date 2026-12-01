//! The tray menu's wire shapes: a node's properties (`MenuProps`), the tree (`MenuNode`,
//! `Layout`) and their bounded decoding.

use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toggle {
    Checkmark,
    Radio,
}

/// The dbusmenu property names the tray reads (and resets).
pub(super) const MENU_PROPERTY_NAMES: [&str; 7] =
    ["label", "enabled", "visible", "type", "toggle-type", "toggle-state", "children-display"];

/// A dbusmenu item's properties; None = absent (the dbusmenu default applies).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MenuProps {
    pub label: Option<String>,
    pub enabled: Option<bool>,
    pub visible: Option<bool>,
    /// type == "separator".
    pub separator: Option<bool>,
    pub toggle: Option<Toggle>,
    /// 1 on, 0 off, anything else indeterminate.
    pub toggle_state: Option<i32>,
    /// children-display == "submenu".
    pub submenu: Option<bool>,
}

impl MenuProps {
    /// Sets every field `update` carries.
    pub fn merge(&mut self, update: &MenuProps) {
        if update.label.is_some() {
            self.label.clone_from(&update.label);
        }
        self.enabled = update.enabled.or(self.enabled);
        self.visible = update.visible.or(self.visible);
        self.separator = update.separator.or(self.separator);
        self.toggle = update.toggle.or(self.toggle);
        self.toggle_state = update.toggle_state.or(self.toggle_state);
        self.submenu = update.submenu.or(self.submenu);
    }

    /// Back to absent for each dbusmenu property name in `names`.
    pub fn reset(&mut self, names: &[String]) {
        for n in names {
            match n.as_str() {
                "label" => self.label = None,
                "enabled" => self.enabled = None,
                "visible" => self.visible = None,
                "type" => self.separator = None,
                "toggle-type" => self.toggle = None,
                "toggle-state" => self.toggle_state = None,
                "children-display" => self.submenu = None,
                _ => {}
            }
        }
    }
}

/// `a{sv}` at `it`: the properties the tray reads; any other key (icon-data,
/// icon-name, shortcut…) and any value of an unexpected type is skipped.
pub(super) fn menu_props(it: &mut Iter<'_>) -> Option<MenuProps> {
    if sig(it).as_deref() != Some("a{sv}") {
        return None;
    }
    let mut p = MenuProps::default();
    let mut entries = it.recurse(ArgType::Array)?;
    while let Some(mut entry) = entries.recurse(ArgType::DictEntry) {
        let key = entry.read::<&str>().ok()?;
        let mut v = entry.recurse(ArgType::Variant)?;
        match key {
            "label" => p.label = v.get::<&str>().map(label),
            "enabled" => p.enabled = v.get::<bool>(),
            "visible" => p.visible = v.get::<bool>(),
            "type" => p.separator = v.get::<&str>().map(|t| t == "separator"),
            "toggle-type" => {
                p.toggle = v.get::<&str>().and_then(|t| match t {
                    "checkmark" => Some(Toggle::Checkmark),
                    "radio" => Some(Toggle::Radio),
                    _ => None,
                });
            }
            "toggle-state" => p.toggle_state = v.get::<i32>(),
            "children-display" => p.submenu = v.get::<&str>().map(|d| d == "submenu"),
            _ => {}
        }
        entries.next();
    }
    Some(p)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuNode {
    pub id: i32,
    pub props: MenuProps,
    pub children: Vec<MenuNode>,
}

impl MenuNode {
    pub fn label(&self) -> &str {
        self.props.label.as_deref().unwrap_or("")
    }

    pub fn is_visible(&self) -> bool {
        self.props.visible.unwrap_or(true)
    }

    pub fn is_enabled(&self) -> bool {
        self.props.enabled.unwrap_or(true)
    }

    pub fn is_separator(&self) -> bool {
        self.props.separator.unwrap_or(false)
    }

    /// children-display = "submenu", or children already known.
    pub fn has_submenu(&self) -> bool {
        self.props.submenu == Some(true) || !self.children.is_empty()
    }

    fn find(&self, id: i32) -> Option<&MenuNode> {
        if self.id == id {
            return Some(self);
        }
        self.children.iter().find_map(|c| c.find(id))
    }

    fn find_mut(&mut self, id: i32) -> Option<&mut MenuNode> {
        if self.id == id {
            return Some(self);
        }
        self.children.iter_mut().find_map(|c| c.find_mut(id))
    }

    fn count(&self) -> usize {
        self.children.iter().map(|c| 1 + c.count()).sum()
    }

    /// After a re-read: a descendant back without children but announced as
    /// a submenu (a depth-1 `GetLayout` never sends grandchildren) keeps the
    /// children fetched before under the same id; `old` are the children
    /// this node had before.
    fn carry_over(&mut self, mut old: Vec<MenuNode>) {
        for child in &mut self.children {
            let Some(i) = old.iter().position(|o| o.id == child.id) else { continue };
            let before = old.swap_remove(i);
            if child.children.is_empty() && child.props.submenu == Some(true) {
                child.children = before.children;
            } else {
                child.carry_over(before.children);
            }
        }
    }

    fn levels(&self) -> usize {
        self.children.iter().map(|c| 1 + c.levels()).max().unwrap_or(0)
    }

    /// Keeps at most `budget` descendants and nothing deeper than
    /// MAX_MENU_DEPTH (this node at `depth`), in document order.
    fn bound(&mut self, depth: usize, budget: &mut usize) {
        if depth >= MAX_MENU_DEPTH {
            self.children.clear();
            return;
        }
        let mut kept = 0;
        for child in &mut self.children {
            if *budget == 0 {
                break;
            }
            *budget -= 1;
            kept += 1;
            child.bound(depth + 1, budget);
        }
        self.children.truncate(kept);
    }
}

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
pub(super) fn layout(it: &mut Iter<'_>) -> Result<Layout, CallError> {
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
