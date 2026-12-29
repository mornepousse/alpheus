//! A tray item's menu as the bar draws it: rows of cells inside a pixel frame.
//!
//! The frame is the painter's; the launcher's list rendering and keys
//! (`alpheus_bar::widgets::list`, `alpheus_surface::keys`), one level at a time — a submenu replaces
//! the list in the same popup, its first row `◂ <parent>` (drill-down; see
//! docs/decisions.md, "A submenu opens in the same popup"). Pure: it reads the session's `Layout` and answers with a
//! `MenuAction`; the D-Bus calls and the popup are the wiring's.
//! Never selects a separator, a disabled or a hidden entry.
//!
//! Never:
//! - run anything itself: choosing an entry sends the application a `clicked` event, and the bar
//!   runs no command of its own (docs/features/tray.md);
//! - draw an item's icon, or let a label's mnemonic or a control character into a cell
//!   (`alpheus_bar::widgets::list` writes every row through `Grid::write`);
//! - graft a late submenu once the selection has moved (docs/decisions.md, "A late submenu graft is
//!   refused once the selection has moved").
//!
//! See: docs/features/tray.md ("Menus"), docs/decisions.md ("A submenu opens in the same popup").

use alpheus_bar::widgets::list;
use alpheus_session_bus::codec::menu::layout::Layout;
use alpheus_session_bus::codec::menu::menu_node::MenuNode;
use alpheus_surface::keys::key::Key;

mod render;

/// What a menu interaction asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MenuAction {
    Nothing,
    Redraw,
    Close,
    /// The user chose this entry: Event(id, "clicked"), then close.
    Click(i32),
    /// Entering this submenu: fetch it if its children are not known (MenuSession::fetch_submenu).
    Submenu(i32),
}

/// Most cells a menu takes across (labels truncated beyond).
pub(crate) const MENU_MAX_COLUMNS: u16 = 48;
/// Fewest cells across: a menu of one short label still reads as a menu.
const MENU_MIN_COLUMNS: u16 = 12;
/// The layout's root (dbusmenu id 0).
const ROOT: i32 = 0;
const BACK: char = '◂';
const SUBMENU: &str = "▸";
const MORE_ABOVE: char = '▴';
const MORE_BELOW: char = '▾';
const EMPTY: &str = "empty";

/// One level of the drill-down: the node whose children are listed, the selected entry (by id, so a
/// layout change keeps it) and the first entry shown.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Level {
    parent: i32,
    selected: Option<i32>,
    top: usize,
}

const ROOT_LEVEL: Level = Level { parent: ROOT, selected: None, top: 0 };

/// The open menu's view state: a stack of levels (drill-down), each with its selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Menu {
    levels: Vec<Level>,
    /// Content rows (the header row included), from `set_rows`.
    rows: usize,
}

impl Default for Menu {
    fn default() -> Self {
        Menu::new()
    }
}

pub(super) fn selectable(n: &MenuNode) -> bool {
    !n.is_separator() && n.is_enabled()
}

/// `parent`'s visible children, in order (empty when `parent` is unknown).
fn entries_of(parent: i32, layout: &Layout) -> Vec<&MenuNode> {
    layout.node(parent).map(|n| n.children.iter().filter(|c| c.is_visible()).collect()).unwrap_or_default()
}

/// Whether the level entered at `parent` is still alive: it has visible children to list, and its
/// own entry — among `host`, the entries of the level it was entered from — is still visible (by
/// construction of `host`) and selectable. The one predicate `enter` and `relayout` both use: the
/// first refuses to push a level that fails it, the second pops one that no longer passes it.
pub(super) fn level_alive(parent: i32, host: &[&MenuNode], layout: &Layout) -> bool {
    let has_children = layout.node(parent).is_some_and(|n| n.children.iter().any(MenuNode::is_visible));
    has_children && host.iter().any(|e| e.id == parent && selectable(e))
}

impl Menu {
    pub(crate) fn new() -> Menu {
        Menu { levels: vec![ROOT_LEVEL], rows: usize::MAX }
    }

    /// The current level; the root one if the stack were ever empty (it never is: `back` and
    /// `relayout` keep the root — and a panic here would take the bar down).
    fn level(&self) -> &Level {
        self.levels.last().unwrap_or(&ROOT_LEVEL)
    }

    fn level_mut(&mut self) -> &mut Level {
        if self.levels.is_empty() {
            self.levels.push(ROOT_LEVEL);
        }
        let last = self.levels.len() - 1; // at least 1 entry here
        &mut self.levels[last]
    }

    /// The current level's selected entry, if any (the wiring checks it still
    /// matches a submenu fetch before grafting a reply that may have arrived late).
    pub(crate) fn selected(&self) -> Option<i32> {
        self.level().selected
    }

    /// 1 when the current level is a submenu: its `◂ parent` header row.
    fn header(&self) -> usize {
        usize::from(self.levels.len() > 1)
    }

    /// Entry rows visible under the header.
    fn entry_rows(&self) -> usize {
        self.rows.saturating_sub(self.header()).max(1)
    }

    /// The visible entries of the current level (hidden ones skipped), in order.
    pub(crate) fn entries<'a>(&self, layout: &'a Layout) -> Vec<&'a MenuNode> {
        entries_of(self.level().parent, layout)
    }

    /// Index of the selected entry in `entries`, if it is still there and selectable.
    pub(super) fn selected_index(&self, entries: &[&MenuNode]) -> Option<usize> {
        let id = self.level().selected?;
        entries.iter().position(|e| e.id == id && selectable(e))
    }

    /// Selects `entries[i]` and keeps it visible.
    fn select(&mut self, entries: &[&MenuNode], i: usize) {
        let rows = self.entry_rows();
        let level = self.level_mut();
        level.selected = Some(entries[i].id);
        level.top = list::keep_visible(i, level.top, rows, entries.len());
    }

    /// The selection moved by `delta` over selectable entries (none selected yet: the first or
    /// last one, by direction); Redraw when it changed.
    fn step(&mut self, delta: i32, layout: &Layout) -> MenuAction {
        let entries = self.entries(layout);
        let ok = |i: usize| selectable(entries[i]);
        let to = match self.selected_index(&entries) {
            Some(i) => list::step(i, delta, entries.len(), ok),
            None if delta > 0 => match list::first_selectable(entries.len(), ok) {
                Some(i) => i,
                None => return MenuAction::Nothing,
            },
            None => match list::last_selectable(entries.len(), ok) {
                Some(i) => i,
                None => return MenuAction::Nothing,
            },
        };
        if self.selected_index(&entries) == Some(to) {
            return MenuAction::Nothing;
        }
        self.select(&entries, to);
        MenuAction::Redraw
    }

    /// What choosing `entries[i]` does: enter its submenu, or click it.
    fn choose(entry: &MenuNode) -> MenuAction {
        if entry.has_submenu() { MenuAction::Submenu(entry.id) } else { MenuAction::Click(entry.id) }
    }

    /// ↑ ↓ (and Ctrl+P/N, PageUp/PageDown, Home/End) move over enabled non-separator entries; Enter runs
    /// (Click) or enters a submenu (Submenu); → enters a submenu; ← goes back one level (at the root:
    /// Nothing); Escape → Close; anything else → Nothing.
    pub(crate) fn key(&mut self, k: Key, layout: &Layout) -> MenuAction {
        let page = i32::try_from(self.entry_rows()).unwrap_or(i32::MAX);
        match k {
            Key::Up | Key::CtrlP => self.step(-1, layout),
            Key::Down | Key::CtrlN => self.step(1, layout),
            Key::PageUp => self.step(-page, layout),
            Key::PageDown => self.step(page, layout),
            Key::Home => self.step(i32::MIN, layout),
            Key::End => self.step(i32::MAX, layout),
            Key::Enter => {
                let entries = self.entries(layout);
                self.selected_index(&entries).map_or(MenuAction::Nothing, |i| Self::choose(entries[i]))
            }
            Key::Right => {
                let entries = self.entries(layout);
                match self.selected_index(&entries).map(|i| entries[i]) {
                    Some(e) if e.has_submenu() => MenuAction::Submenu(e.id),
                    _ => MenuAction::Nothing,
                }
            }
            Key::Left => self.back(),
            Key::Escape => MenuAction::Close,
            _ => MenuAction::Nothing,
        }
    }

    /// Goes back one level, like `←`; a press on the `◂ parent` header row does the same
    /// (reason not recorded). `Nothing` at the root: there is no level left to pop.
    fn back(&mut self) -> MenuAction {
        if self.levels.len() > 1 {
            self.levels.pop();
            MenuAction::Redraw
        } else {
            MenuAction::Nothing
        }
    }

    /// The entry under content row `row` (frame excluded; the header is no entry).
    fn entry_at(&self, row: u16, entries: &[&MenuNode]) -> Option<usize> {
        let row = usize::from(row).checked_sub(self.header())?;
        if row >= self.entry_rows() {
            return None;
        }
        let i = self.top(entries) + row;
        (i < entries.len()).then_some(i)
    }

    /// Pointer over content row `row` (frame excluded): selects it if selectable. Hovering the
    /// header (a submenu's `◂ parent` row) selects nothing.
    pub(crate) fn hover(&mut self, row: u16, layout: &Layout) -> MenuAction {
        let entries = self.entries(layout);
        match self.entry_at(row, &entries) {
            Some(i) if selectable(entries[i]) && self.selected_index(&entries) != Some(i) => {
                self.select(&entries, i);
                MenuAction::Redraw
            }
            _ => MenuAction::Nothing,
        }
    }

    /// Left press on content row `row`: Click, Submenu, back a level (the header row; there is none
    /// at the root, so row 0 there is the first entry), or Nothing (separator, disabled).
    pub(crate) fn press(&mut self, row: u16, layout: &Layout) -> MenuAction {
        if row == 0 && self.header() == 1 {
            return self.back();
        }
        let entries = self.entries(layout);
        match self.entry_at(row, &entries) {
            Some(i) if selectable(entries[i]) => {
                self.select(&entries, i);
                Self::choose(entries[i])
            }
            _ => MenuAction::Nothing,
        }
    }

    /// Wheel inside the menu: moves the selection.
    pub(crate) fn scroll(&mut self, steps: i32, layout: &Layout) -> MenuAction {
        self.step(steps, layout)
    }

    /// Enters `id`'s level once its children are known (after Submenu, when the layout has them).
    /// Refused (never pushed) when `id` is not a selectable entry with a submenu of the *current*
    /// level (`level_alive`): a stale asynchronous `enter` reaching the menu after the user went
    /// back (or into a different submenu) must not push a level for an id that is no longer, or
    /// never was, an entry here.
    pub(crate) fn enter(&mut self, id: i32, layout: &Layout) -> bool {
        if self.levels.iter().any(|l| l.parent == id) {
            return false;
        }
        let host = self.entries(layout);
        if !level_alive(id, &host, layout) {
            return false;
        }
        self.levels.push(Level { parent: id, selected: None, top: 0 });
        self.relayout(layout);
        true
    }

    /// After a layout change: selection kept by entry id, levels whose parent vanished popped.
    /// A level stays alive by the same `level_alive` predicate `enter` uses to push one, checked
    /// outward from the root so a level is never kept once the one above it was already popped.
    pub(crate) fn relayout(&mut self, layout: &Layout) {
        let mut alive = 1; // the root level is never popped
        while alive < self.levels.len() {
            let host = entries_of(self.levels[alive - 1].parent, layout);
            if !level_alive(self.levels[alive].parent, &host, layout) {
                break;
            }
            alive += 1;
        }
        self.levels.truncate(alive);

        for depth in 0..self.levels.len() {
            let parent = self.levels[depth].parent;
            let entries = entries_of(parent, layout);
            let kept = self.levels[depth].selected.and_then(|id| entries.iter().position(|e| e.id == id && selectable(e)));
            let index = kept.or_else(|| list::first_selectable(entries.len(), |i| selectable(entries[i])));
            let rows = self.rows.saturating_sub(usize::from(depth > 0)).max(1);
            let level = &mut self.levels[depth];
            level.selected = index.map(|i| entries[i].id);
            level.top = list::keep_visible(index.unwrap_or(0), level.top, rows, entries.len());
        }
    }
}
