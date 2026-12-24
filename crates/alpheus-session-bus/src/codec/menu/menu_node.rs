//! `MenuNode`, one node of a menu and what is below it.

use crate::wire::names::MAX_MENU_DEPTH;

use crate::codec::menu::menu_props::MenuProps;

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

    pub(super) fn find(&self, id: i32) -> Option<&MenuNode> {
        if self.id == id {
            return Some(self);
        }
        self.children.iter().find_map(|c| c.find(id))
    }

    pub(super) fn find_mut(&mut self, id: i32) -> Option<&mut MenuNode> {
        if self.id == id {
            return Some(self);
        }
        self.children.iter_mut().find_map(|c| c.find_mut(id))
    }

    pub(super) fn count(&self) -> usize {
        self.children.iter().map(|c| 1 + c.count()).sum()
    }

    /// After a re-read: a descendant back without children but announced as
    /// a submenu (a depth-1 `GetLayout` never sends grandchildren) keeps the
    /// children fetched before under the same id; `old` are the children
    /// this node had before.
    pub(super) fn carry_over(&mut self, mut old: Vec<MenuNode>) {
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

    pub(super) fn levels(&self) -> usize {
        self.children.iter().map(|c| 1 + c.levels()).max().unwrap_or(0)
    }

    /// Keeps at most `budget` descendants and nothing deeper than
    /// MAX_MENU_DEPTH (this node at `depth`), in document order.
    pub(super) fn bound(&mut self, depth: usize, budget: &mut usize) {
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
