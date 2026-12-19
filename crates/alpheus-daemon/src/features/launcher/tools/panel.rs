//! The Super+X command panel's model: its tabs, the rows of the open tab and the actions a
//! tool's detail card lists. Pure: no thread, no command, no log.
//!
//! See: docs/features/tools-menu.md ("The command panel").

use super::catalog::{BUILTINS, BuiltinAction, Catalog, Choices, Entry, EntryKind, Item};

/// How many tools the All tab's Recent section holds at most.
pub const RECENT_MAX: usize = 4;

/// A tab of the strip: All, then each category that holds a tool, in category order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    All,
    /// An index into `Catalog::categories`.
    Category(usize),
}

/// A section label of the All tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Label {
    Pinned,
    Recent,
    /// An index into `Catalog::categories`: its hue dot and its name in capitals.
    Category(usize),
    /// The Keybindings level's All tab: an index into `Binds::groups`, its name in capitals.
    Group(usize),
}

/// A row of the open tab: a section label, or a tool (an index into `Catalog::entries`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelRow {
    Section(Label),
    Tool(usize),
}

/// The panel's tabs, the open one and its rows. Built at open and at each tab change, from the
/// catalog and the Recent entries read once at open: nothing else is kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Panel {
    pub tabs: Vec<Tab>,
    /// An index into `tabs`.
    pub active: usize,
    pub rows: Vec<PanelRow>,
}

/// The entries Pinned lists: the root's, in its order (`[tools] root`, then the user entries with
/// no category).
fn pinned(catalog: &Catalog) -> Vec<usize> {
    catalog.root_rows().into_iter().filter_map(|r| if let Item::Entry(e) = r { Some(e) } else { None }).collect()
}

impl Panel {
    /// The panel on tab `active` (past the last: the last), `recent` its Recent section.
    pub fn build(catalog: &Catalog, recent: &[usize], active: usize) -> Panel {
        let rows = catalog.root_rows();
        let mut tabs = vec![Tab::All];
        // `root_rows` lists only the categories that hold an entry, in category order.
        tabs.extend(rows.iter().filter_map(|r| if let Item::Category(k) = *r { Some(Tab::Category(k)) } else { None }));
        let active = active.min(tabs.len().saturating_sub(1));
        let mut out = Vec::new();
        match tabs.get(active).copied().unwrap_or(Tab::All) {
            Tab::All => {
                let mut section = |label: Label, tools: Vec<usize>| {
                    if !tools.is_empty() {
                        out.push(PanelRow::Section(label));
                        out.extend(tools.into_iter().map(PanelRow::Tool));
                    }
                };
                section(Label::Pinned, pinned(catalog));
                section(Label::Recent, recent.to_vec());
                for tab in &tabs {
                    if let Tab::Category(k) = *tab {
                        section(Label::Category(k), catalog.category_rows(k));
                    }
                }
            }
            Tab::Category(k) => out.extend(catalog.category_rows(k).into_iter().map(PanelRow::Tool)),
        }
        Panel { tabs, active, rows: out }
    }

    /// The selectable rows' entries, in row order: a tool shown twice is there twice.
    pub fn tools(&self) -> impl Iterator<Item = usize> + '_ {
        self.rows.iter().filter_map(|r| if let PanelRow::Tool(e) = *r { Some(e) } else { None })
    }
}

/// One row is this many eighths: the unit the panel's list is measured in.
const ROW: usize = crate::list::EIGHTHS as usize;

/// Eighths of a row the panel lifts its rows from the blank row under the search field down to the
/// footer's line: the gap field to tabs is half a row, not a whole one.
pub const HEAD_LIFT: usize = 4;

/// Eighths of a row between a two-line tool and the two-line tool, or the section label, right
/// under it.
pub const ITEM_GAP: usize = 3;

/// The list pane's capacity in eighths of a row: its `pane_rows` lines, and for the panel the
/// half row its lift gives back.
pub const fn pane_eighths(pane_rows: usize, look_panel: bool) -> usize {
    pane_rows * ROW + if look_panel { HEAD_LIFT } else { 0 }
}

/// The panel's page for a pane of `pane_rows` lines: its capacity in eighths of a row and the
/// eighths between a two-line tool and what follows it. The one place the view, the model's page
/// and the letters read them from.
pub const fn panel_page(pane_rows: usize) -> (usize, usize) {
    (pane_eighths(pane_rows, true), ITEM_GAP)
}

/// A line of the list: a section label, or the first of a tool's two (`tool` indexes the
/// selectable rows, `Panel::tools` at home). `at` and `height` are in eighths of a row.
#[derive(Debug, Clone, Copy)]
pub struct Line {
    pub at: usize,
    pub height: usize,
    pub row: PanelRow,
    pub tool: usize,
}

impl Line {
    /// Whether this is a tool drawn whole in a pane of `capacity` eighths from `start`: a tool cut
    /// by the pane's edge is not drawn (nor its capsule, nor does a click or a letter reach it).
    pub fn drawn(&self, start: usize, capacity: usize) -> bool {
        matches!(self.row, PanelRow::Tool(_)) && self.at >= start && self.at + self.height <= start + capacity
    }
}

/// A row of a list of labels and items, whatever they hold: the panel's `Line` without its row.
/// `at` is where it is drawn (its gap above is before it) and `height` what it takes, both in
/// eighths of a row.
#[derive(Debug, Clone, Copy)]
pub struct Slot {
    pub at: usize,
    pub item: bool,
    pub height: usize,
    /// The item's index among the items; a label's, the next item's.
    pub tool: usize,
}

impl Slot {
    /// Whether this is an item drawn whole in a pane of `capacity` eighths from `start`.
    pub fn drawn(&self, start: usize, capacity: usize) -> bool {
        self.item && self.at >= start && self.at + self.height <= start + capacity
    }
}

/// The list's rows, then the first eighth shown: tool `top` (with its label right above it), moved
/// down only as far as tool `selected` needs to show whole. Shared by the view and the letters, so
/// a letter reaches exactly the tools drawn. `capacity` is in eighths of a row, `gap` the eighths
/// between consecutive two-line tools.
pub fn window(rows: &[PanelRow], top: usize, selected: Option<usize>, capacity: usize, gap: usize) -> (Vec<Line>, usize) {
    let kinds = rows.iter().map(|r| match r {
        PanelRow::Tool(_) => (true, 2),
        PanelRow::Section(_) => (false, 1),
    });
    let (slots, start) = window_of(kinds, top, selected, capacity, gap);
    let lines = rows.iter().zip(slots).map(|(&row, s)| Line { at: s.at, height: s.height, row, tool: s.tool }).collect();
    (lines, start)
}

/// `window` over rows known only as label (`false`) or item (`true`), and the lines each takes: a
/// two-line item right after a two-line item sits `gap` eighths lower, and so does a label right
/// after one; one-line rows never do. A label at the window's top has its gap above the first
/// eighth shown: it shows none.
pub fn window_of(
    rows: impl Iterator<Item = (bool, usize)>,
    top: usize,
    selected: Option<usize>,
    capacity: usize,
    gap: usize,
) -> (Vec<Slot>, usize) {
    let mut lines = Vec::with_capacity(rows.size_hint().0);
    let (mut at, mut tool, mut after_tall) = (0, 0, false);
    for (item, height) in rows {
        let tall = item && height == 2;
        at += if (tall || !item) && after_tall { gap } else { 0 };
        lines.push(Slot { at, item, height: height * ROW, tool });
        at += height * ROW;
        tool += usize::from(item);
        after_tall = tall;
    }
    let total = at;
    // The first line of tool `k`, its label's when the label is right above it.
    let begin = |k: usize| {
        let Some(i) = lines.iter().position(|x| x.item && x.tool == k) else { return 0 };
        let above = i.checked_sub(1).and_then(|p| lines.get(p)).filter(|x| !x.item);
        above.or_else(|| lines.get(i)).map_or(0, |x| x.at)
    };
    let mut start = begin(top);
    if let Some(selected) = selected {
        let first = begin(selected);
        let end = lines.iter().find(|x| x.item && x.tool == selected).map_or(0, |x| x.at + x.height);
        if end > start + capacity {
            start = end - capacity;
        }
        start = start.min(first);
    }
    (lines, start.min(total.saturating_sub(capacity)))
}

/// The entry a history key names: its own key, or one of its fixed choices' (`<key>/<choice>`).
fn entry_of(catalog: &Catalog, key: &str) -> Option<usize> {
    catalog.entries.iter().position(|e| e.key == key).or_else(|| {
        catalog.entries.iter().position(|e| {
            matches!(e.choices, Choices::Fixed(_)) && key.strip_prefix(e.key.as_str()).is_some_and(|rest| rest.starts_with('/'))
        })
    })
}

/// The Recent section: the first `n` distinct entries `keys` (the launcher's history keys, newest
/// first) name that still show, ready, and are not pinned. A key of no shown entry, or of a dim one, is skipped.
pub fn recent_entries(catalog: &Catalog, keys: &[String], n: usize) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    for key in keys {
        if out.len() >= n {
            break;
        }
        if let Some(e) = entry_of(catalog, key)
            && !out.contains(&e)
            && !catalog.is_pinned(e)
            && catalog.entries.get(e).is_some_and(|x| x.blocked.is_none())
        {
            out.push(e);
        }
    }
    out
}

/// A line of a tool's detail card, derived from what the tool is (never written per tool).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action<'a> {
    /// `Run ⏎`.
    Run,
    /// `Open ⏎`: it opens a panel or a box of its own.
    Open,
    /// `Choose →`: it has choices.
    Choose,
    /// `Type <label> ⏎`: it asks for a text, under this label.
    Type(&'a str),
    /// `Confirm ⏎ ⏎`: it asks first.
    Confirm,
    /// `Turn on/off ⏎`: a state it flips.
    Toggle,
    /// `Quick key <letter>`.
    QuickKey(char),
}

/// Whether a built-in's action opens something rather than doing it at once.
fn opens(action: BuiltinAction) -> bool {
    matches!(
        action,
        BuiltinAction::Quick(_)
            | BuiltinAction::Tab
            | BuiltinAction::Preset(_)
            | BuiltinAction::Notes
            | BuiltinAction::Timer
            | BuiltinAction::Clipboard
            | BuiltinAction::Emoji
            | BuiltinAction::Power
            | BuiltinAction::Kill
            | BuiltinAction::Binds
            | BuiltinAction::Popup(_)
    )
}

/// The detail card's actions for `entry`: what Enter does first (choose, type, flip, confirm,
/// open or run), what follows it (a prompt after a choice, a question after any of them: a toggle
/// that asks lists the flip, then the question), then its letter. A dim row: `Open` or nothing.
pub fn actions(entry: &Entry) -> Vec<Action<'_>> {
    // A dim row: Enter opens the place that turns it on, or only says why.
    if let Some(why) = &entry.blocked {
        return if why.tab().is_some() { vec![Action::Open] } else { Vec::new() };
    }
    let choices = !matches!(entry.choices, Choices::None);
    let mut out = Vec::new();
    if choices {
        out.push(Action::Choose);
    }
    if let Some(label) = &entry.ask {
        out.push(Action::Type(label));
    }
    // A plain tool that asks: the question is what Enter does, no `Run` above it.
    if out.is_empty() && (entry.has_state || !entry.confirm) {
        let builtin = match entry.kind {
            EntryKind::Builtin(b) => BUILTINS.get(b).map(|b| b.action),
            EntryKind::User(_) => None,
        };
        out.push(if entry.has_state {
            Action::Toggle
        } else if builtin.is_some_and(opens) {
            Action::Open
        } else {
            Action::Run
        });
    }
    if entry.confirm {
        out.push(Action::Confirm);
    }
    out.extend(entry.letter.map(Action::QuickKey));
    out
}

#[cfg(test)]
mod tests;
