//! The Tools menu's levels, rows and confirmation question: which rows the
//! current level lists, what Enter does on each, how the question is asked and expires. Pure: no
//! thread, no command, no log; the model (`Launcher`) owns the query and the selection and ranks
//! the rows with its own `Ranker`, the host runs the jobs and arms the deadline.

use super::binds::{self, Binds};
use super::catalog::{BUILTINS, BuiltinAction, Catalog, Choices, EntryKind, Item};
use super::config::ToolsConfig;
use super::panel::{self, Panel, PanelRow, window};
use crate::features::launcher::matching::ToolHitRow;
use crate::features::launcher::sources::PATH_JOIN;
use crate::session::{self, Activation as Ask};
use std::path::PathBuf;
use std::time::Instant;

/// One `state` to read: the catalog entry, its 1-based position in launcher.toml (what a log names
/// it by) and its argv.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateJob {
    pub entry: usize,
    pub position: usize,
    pub argv: Vec<String>,
}

/// How many states a menu's reads found so far, carried across a preempted job's slices so the
/// last one logs the whole menu's totals.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub on: usize,
    pub off: usize,
    pub unknown: usize,
}

/// What the reader thread is asked: the states of every entry that has one, a `choices_cmd`, or
/// the wallpaper folder's names. A choices or folder job carries the token of the open it answers:
/// a delivery with another token is stale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    /// The entries to read, and the counts of the slices already read (none for a first slice).
    States(Vec<StateJob>, Counts),
    Choices {
        entry: usize,
        position: usize,
        argv: Vec<String>,
        token: u64,
    },
    /// The wallpaper built-in's level: `dir`'s image names, answered as a choices read.
    Folder {
        entry: usize,
        dir: PathBuf,
        token: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Root,
    Category(usize),
    /// The choices of the catalog entry.
    Choices {
        entry: usize,
    },
    /// The text the entry asks for: one row, the typed query is its answer.
    Prompt {
        entry: usize,
    },
    /// The compositor's key bindings (`ToolsState::binds`), on the tab `bind_tab`.
    Binds,
}

/// A row's identity, stable while the rows around it change: the question and the selection
/// follow it, never an index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowId {
    Category(usize),
    Entry(usize),
    /// A choice of the entry: an index into its fixed choices or into the lines read.
    Choice(usize, usize),
    /// The prompt row of the entry.
    Prompt(usize),
    /// A key binding of the Keybindings level: an index into `Binds::binds`.
    Bind(usize),
}

/// What a row shows at its right edge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trail {
    None,
    /// ` ›`: a category, or an entry with choices.
    Chevron,
    /// The quick panel's switch, for a state that is known.
    Switch(bool),
    /// A flat search's row: its category, dimmed after the entry (empty for a root entry).
    Category(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolRow {
    pub id: RowId,
    pub icon: Option<char>,
    pub text: String,
    pub trail: Trail,
}

/// What a row runs. `Builtin` indexes `catalog::BUILTINS`; `User` names the catalog entry (its
/// `EntryKind::User` indexes the `[[tools.entry]]` list), the chosen line and the typed text, whole.
/// The text is never written to a log or to the history.
#[derive(Clone, PartialEq, Eq)]
pub enum ToolAction {
    /// A built-in (an index into `BUILTINS`), with its fixed choice and typed text when it has them.
    Builtin {
        index: usize,
        choice: Option<String>,
        text: Option<String>,
    },
    User {
        entry: usize,
        choice: Option<String>,
        text: Option<String>,
    },
}

// By hand: the typed text never reaches a `{:?}`, a panic message or an assertion's output.
impl std::fmt::Debug for ToolAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ToolAction::Builtin { index, choice, text } => {
                write!(f, "Builtin {{ index: {index}, choice: {choice:?}, text: {} }}", if text.is_some() { "Some(..)" } else { "None" })
            }
            ToolAction::User { entry, choice, text } => {
                write!(f, "User {{ entry: {entry}, choice: {choice:?}, text: {} }}", if text.is_some() { "Some(..)" } else { "None" })
            }
        }
    }
}

/// What `ToolsState::enter` decided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// A level was opened; a `choices_cmd` entry carries the read to start.
    Drill(Option<Job>),
    /// The question shows (or shows again).
    Ask,
    /// Too soon after the question: nothing.
    Wait,
    Run(ToolAction),
    /// The Keybindings built-in: the glue reads the bindings, then `open_binds` opens the level,
    /// `up` landing on the given row (from the root's flat search, the entry in its category).
    Binds(usize),
}

pub struct ToolsState {
    pub catalog: Catalog,
    level: Level,
    /// The levels above the current one, each with the selection to restore.
    stack: Vec<(Level, usize)>,
    /// Per catalog entry: its state, when known.
    states: Vec<Option<bool>>,
    /// The lines a `choices_cmd` read delivered, for the entry whose level is open.
    dynamic: Option<(usize, Vec<String>)>,
    /// A `choices_cmd` is being read for the open level.
    pub reading: bool,
    /// The choice the open prompt level follows, when its entry has choices; set by each
    /// `drill_prompt`, read only while a prompt is open.
    asked: Option<String>,
    /// The question pending and the instant it expires.
    question: Option<(RowId, Instant)>,
    /// The token of the choices read the open level waits for.
    token: u64,
    /// Bumped by everything that changes the rows a level lists (level, lines, states): the
    /// model rebuilds its copy of them only when it moved.
    rev: u64,
    /// The flat search's rows and their candidates, built once: every entry, then every fixed
    /// choice. Never a dynamic choice.
    flat: Vec<ToolRow>,
    flat_hits: Vec<ToolHitRow>,
    /// The cells (columns, rows) the Super+X box is sized to, once `open_panel` opened it: set
    /// once per open, kept at every level. While set, the root's letters run their tools.
    panel: Option<(u16, u16)>,
    /// The eighths of a row of the panel's list pane as drawn: the rows it was sized to at open,
    /// then the box's own (`set_pane_eighths`, a size the compositor imposed). A letter reaches
    /// only the tools drawn in them.
    pane_eighths: usize,
    /// The panel's tabs and rows, while it is opened: the root lists its open tab's tools.
    home: Option<Panel>,
    /// Its Recent section, read once at open.
    recent: Vec<usize>,
    /// Per catalog entry with fixed choices: the chip picked on its row in the panel's search, if any.
    picked: Vec<Option<usize>>,
    /// The wallpaper folder its built-in lists, read only when its level opens.
    folder: Option<PathBuf>,
    /// The key bindings the open Keybindings level lists, and its tab (0: All, k: group k-1):
    /// held only while that level is open, dropped when it is left.
    binds: Option<Binds>,
    bind_tab: usize,
}

impl ToolsState {
    pub fn new(catalog: Catalog) -> ToolsState {
        let states = vec![None; catalog.entries.len()];
        let mut state = ToolsState {
            catalog,
            level: Level::Root,
            stack: Vec::new(),
            states,
            dynamic: None,
            reading: false,
            asked: None,
            question: None,
            token: 0,
            rev: 0,
            flat: Vec::new(),
            flat_hits: Vec::new(),
            panel: None,
            pane_eighths: 0,
            home: None,
            recent: Vec::new(),
            picked: Vec::new(),
            folder: None,
            binds: None,
            bind_tab: 0,
        };
        state.build_flat();
        state
    }

    /// The wallpaper folder the Wallpaper built-in's level lists (None: the built-in is not shown).
    /// Only kept: nothing is read before that level opens.
    pub fn with_folder(mut self, dir: Option<PathBuf>) -> ToolsState {
        self.folder = dir;
        self
    }

    fn build_flat(&mut self) {
        let mut flat = Vec::new();
        let mut hits = Vec::new();
        for f in self.catalog.flat() {
            let Some(e) = self.catalog.entries.get(f.entry) else { continue };
            let (id, text, key) = match (f.choice, &e.choices) {
                (Some(k), Choices::Fixed(list)) => {
                    let Some(choice) = list.get(k) else { continue };
                    (RowId::Choice(f.entry, k), format!("{} · {choice}", e.name), self.catalog.choice_key(f.entry, choice))
                }
                _ => (RowId::Entry(f.entry), e.name.clone(), e.key.clone()),
            };
            let category = e.category.and_then(|c| self.catalog.categories.get(c)).map(|c| c.name.as_str());
            let path_text = category.map(|c| format!("{c} {text}")).unwrap_or_default();
            flat.push(ToolRow { id, icon: e.icon, text: text.clone(), trail: Trail::Category(category.unwrap_or_default().to_string()) });
            // `Catalog::flat` lists every entry first, in order: an entry's row is its index.
            hits.push(ToolHitRow { name: text, path_text, key, parent: f.choice.map(|k| (f.entry, k)), category: e.category });
        }
        self.flat = flat;
        self.flat_hits = hits;
    }

    /// See `rev`.
    pub fn rev(&self) -> u64 {
        self.rev
    }

    pub fn level(&self) -> Level {
        self.level
    }

    pub fn at_root(&self) -> bool {
        self.level == Level::Root
    }

    /// Opens the Tools menu as the Super+X panel, its box sized to `columns` × `rows` cells, on its
    /// All tab with `recent` as its Recent section. The caller decides whether the panel is on
    /// (`[tools] panel`). From then on the root lists the open tab's tools.
    pub fn open_panel(&mut self, columns: u16, rows: u16, recent: Vec<usize>) {
        // No room (a very short or narrow output): not opened, the root and the box stay today's.
        self.panel = (columns > 0 && rows > 0).then_some((columns, rows));
        self.pane_eighths = panel::panel_page(usize::from(rows)).0;
        self.home = self.panel.map(|_| Panel::build(&self.catalog, &recent, 0));
        self.recent = recent;
        self.rev += 1;
    }

    /// The panel, at its root (docs/features/tools-menu.md, "The command panel").
    pub fn panel(&self) -> Option<&Panel> {
        self.home.as_ref().filter(|_| self.level == Level::Root)
    }

    /// Opens the tab `step` places from the open one, wrapping: false with no panel at the root or
    /// with All the only tab (nothing to rebuild, nothing to redraw).
    pub fn next_tab(&mut self, step: i32) -> bool {
        let Some(home) = self.panel().filter(|p| p.tabs.len() > 1) else { return false };
        let n = i64::try_from(home.tabs.len()).unwrap_or(1).max(1);
        let to = (i64::try_from(home.active).unwrap_or(0) + i64::from(step)).rem_euclid(n);
        self.open_tab(usize::try_from(to).unwrap_or(0))
    }

    /// Opens tab `tab` (an index into `Panel::tabs`, a click on it): false with no panel at the
    /// root or no such tab.
    pub fn open_tab(&mut self, tab: usize) -> bool {
        if self.panel().is_none_or(|p| tab >= p.tabs.len()) {
            return false;
        }
        self.home = Some(Panel::build(&self.catalog, &self.recent, tab));
        self.rev += 1;
        true
    }

    /// The fixed choices `entry`'s row shows as chips in the panel's search: none for an entry
    /// without them (a `choices_cmd` one keeps its level).
    pub fn chips(&self, entry: usize) -> Option<&[String]> {
        match self.catalog.entries.get(entry).map(|e| &e.choices) {
            Some(Choices::Fixed(list)) if !list.is_empty() => Some(list),
            _ => None,
        }
    }

    /// The chip picked on `entry`'s row in the panel's search, if one is: none is picked until ←/→
    /// or a query that matches a choice's text picks it (Enter never runs a choice the user did
    /// not pick).
    pub fn chip(&self, entry: usize) -> Option<usize> {
        let list = self.chips(entry)?;
        self.picked.get(entry).copied().flatten().filter(|&k| k < list.len())
    }

    /// No chip picked on any row, but those `matched` names (entry, choice): what a new query picks.
    pub fn pick_chips(&mut self, matched: &[(usize, usize)]) {
        self.picked.clear();
        self.picked.resize(self.catalog.entries.len(), None);
        for &(e, k) in matched {
            if let Some(slot) = self.picked.get_mut(e) {
                *slot = Some(k);
            }
        }
    }

    /// Picks the chip `step` places from `entry`'s picked one, stopping at the first and the last;
    /// with none picked, → (a positive step) picks the first and ← nothing. False when it did not
    /// move (no chips, already at that end, or ← with none picked).
    pub fn step_chip(&mut self, entry: usize, step: i32) -> bool {
        let Some(n) = self.chips(entry).map(<[String]>::len) else { return false };
        let to = match self.chip(entry) {
            None if step > 0 => 0,
            None => return false,
            Some(at) => {
                let to = usize::try_from(i64::try_from(at).unwrap_or(0) + i64::from(step)).unwrap_or(0).min(n.saturating_sub(1));
                if to == at {
                    return false;
                }
                to
            }
        };
        if self.picked.len() < self.catalog.entries.len() {
            self.picked.resize(self.catalog.entries.len(), None);
        }
        if let Some(slot) = self.picked.get_mut(entry) {
            *slot = Some(to);
        }
        true
    }

    /// Picks chip `k` on `entry`'s row (a click on it): false when it has no such chip or it is
    /// already the picked one.
    pub fn pick_chip(&mut self, entry: usize, k: usize) -> bool {
        if self.chips(entry).is_none_or(|list| k >= list.len()) || self.chip(entry) == Some(k) {
            return false;
        }
        if self.picked.len() < self.catalog.entries.len() {
            self.picked.resize(self.catalog.entries.len(), None);
        }
        if let Some(slot) = self.picked.get_mut(entry) {
            *slot = Some(k);
        }
        true
    }

    /// The cells the box was sized to at open, at any level: the box keeps its size for the whole open.
    pub fn panel_size(&self) -> Option<(u16, u16)> {
        self.panel
    }

    /// Whether the root shows as the panel's: opened by `open_panel` and at the root.
    pub fn at_panel(&self) -> bool {
        self.panel.is_some() && self.level == Level::Root
    }

    /// The eighths of a row of the panel's list pane in the box drawn (the view, at each layout).
    pub fn set_pane_eighths(&mut self, eighths: usize) {
        self.pane_eighths = eighths;
    }

    /// The open tab's tools the pane draws whole, the list scrolled to tool `top` and tool
    /// `selected` selected: (index into `Panel::tools`, entry), in row order.
    fn drawn(&self, top: usize, selected: Option<usize>) -> Vec<(usize, usize)> {
        let Some(panel) = self.panel() else { return Vec::new() };
        let (lines, start) = window(&panel.rows, top, selected, self.pane_eighths, panel::panel_page(0).1);
        lines
            .iter()
            .filter(|x| x.drawn(start, self.pane_eighths))
            .filter_map(|x| if let PanelRow::Tool(e) = x.row { Some((x.tool, e)) } else { None })
            .collect()
    }

    /// The tool the letter `c` runs, the list scrolled to `top` with `selected` selected: one the
    /// open tab draws whose letter it is, its capsule on screen (index into `Panel::tools`, row;
    /// a tool drawn twice is its first row). A tool listed but not drawn, or not listed, leaves
    /// its letter inert (the key starts the search): no key runs what the user did not see.
    pub fn letter(&self, c: char, top: usize, selected: Option<usize>) -> Option<(usize, RowId)> {
        self.drawn(top, selected)
            .into_iter()
            .find(|&(_, e)| self.catalog.entries.get(e).is_some_and(|e| e.letter == Some(c)))
            .map(|(k, e)| (k, RowId::Entry(e)))
    }

    /// Whether a letter runs anything at the panel's root: one of the tools drawn carries a capsule.
    pub fn root_letters(&self, top: usize, selected: Option<usize>) -> bool {
        self.drawn(top, selected).into_iter().any(|(_, e)| self.catalog.entries.get(e).is_some_and(|e| e.letter.is_some()))
    }

    /// The flat search's rows (every entry, then every fixed choice) and their candidates.
    pub fn flat(&self) -> (&[ToolRow], &[ToolHitRow]) {
        (&self.flat, &self.flat_hits)
    }

    fn entry_row(&self, e: usize) -> Option<ToolRow> {
        let entry = self.catalog.entries.get(e)?;
        let trail = match (&entry.choices, self.states.get(e).copied().flatten()) {
            (Choices::None, Some(on)) => Trail::Switch(on),
            (Choices::None, None) => Trail::None,
            _ => Trail::Chevron,
        };
        Some(ToolRow { id: RowId::Entry(e), icon: entry.icon, text: entry.name.clone(), trail })
    }

    /// The choices of `entry` as the open level lists them: the fixed ones, or the lines read.
    pub fn choice_lines(&self, entry: usize) -> &[String] {
        match self.catalog.entries.get(entry).map(|e| &e.choices) {
            Some(Choices::Fixed(list)) => list,
            Some(Choices::Command) => match &self.dynamic {
                Some((e, lines)) if *e == entry => lines,
                _ => &[],
            },
            _ => &[],
        }
    }

    /// The rows of the current level, in its order.
    pub fn rows(&self) -> Vec<ToolRow> {
        match self.level {
            Level::Binds => self.bind_rows(),
            Level::Root if self.home.is_some() => self.home.iter().flat_map(Panel::tools).filter_map(|e| self.entry_row(e)).collect(),
            Level::Root => self
                .catalog
                .root_rows()
                .into_iter()
                .filter_map(|item| match item {
                    Item::Entry(e) => self.entry_row(e),
                    Item::Category(c) => self.category_row(c),
                })
                .collect(),
            Level::Category(c) => self.catalog.category_rows(c).into_iter().filter_map(|e| self.entry_row(e)).collect(),
            Level::Choices { entry } => self
                .choice_lines(entry)
                .iter()
                .enumerate()
                .map(|(k, line)| ToolRow { id: RowId::Choice(entry, k), icon: None, text: line.clone(), trail: Trail::None })
                .collect(),
            Level::Prompt { entry } => self
                .catalog
                .entries
                .get(entry)
                .and_then(|e| {
                    e.ask_for(self.asked.as_deref()).map(|label| ToolRow {
                        id: RowId::Prompt(entry),
                        icon: e.icon,
                        text: label.to_string(),
                        trail: Trail::None,
                    })
                })
                .into_iter()
                .collect(),
        }
    }

    /// The open tab's key bindings, in the order its list draws them: `<combo>  <description>`,
    /// their group at the right.
    fn bind_rows(&self) -> Vec<ToolRow> {
        let Some(b) = self.binds.as_ref() else { return Vec::new() };
        binds::rows(b, self.bind_tab)
            .into_iter()
            .filter_map(|r| if let PanelRow::Tool(i) = r { Some(i) } else { None })
            .filter_map(|i| {
                let bind = b.binds.get(i)?;
                let group = b.groups.get(bind.group).cloned().unwrap_or_default();
                Some(ToolRow {
                    id: RowId::Bind(i),
                    icon: None,
                    text: format!("{}  {}", bind.combo, bind.description),
                    trail: Trail::Category(group),
                })
            })
            .collect()
    }

    /// The key bindings the open Keybindings level lists: none at any other level.
    pub fn binds(&self) -> Option<&Binds> {
        self.binds.as_ref().filter(|_| self.level == Level::Binds)
    }

    /// Whether bindings are held at all, at any level: what leaving the level must have freed.
    #[cfg(test)]
    pub fn holds_binds(&self) -> bool {
        self.binds.is_some()
    }

    /// The Keybindings level's open tab: 0 is All, k is group k-1.
    pub fn bind_tab(&self) -> usize {
        self.bind_tab
    }

    /// Opens the Keybindings tab `step` places from the open one, wrapping: false off that level
    /// or with one group at most (All is then that group).
    pub fn next_bind_tab(&mut self, step: i32) -> bool {
        let Some(groups) = self.binds().map(|b| b.groups.len()).filter(|&n| n > 1) else { return false };
        let n = i64::try_from(groups + 1).unwrap_or(1);
        let to = (i64::try_from(self.bind_tab).unwrap_or(0) + i64::from(step)).rem_euclid(n);
        self.bind_tab = usize::try_from(to).unwrap_or(0);
        self.rev += 1;
        true
    }

    /// Opens the Keybindings tab `tab` (0 is All, k is group k-1; a click on it): false off that
    /// level or with no such tab.
    pub fn open_bind_tab(&mut self, tab: usize) -> bool {
        if self.binds().is_none_or(|b| tab > b.groups.len()) {
            return false;
        }
        self.bind_tab = tab;
        self.rev += 1;
        true
    }

    /// Opens the Keybindings level on `binds`, on its All tab (`selected`: the row to restore on
    /// the level left, by `up`).
    pub fn open_binds(&mut self, binds: Binds, selected: usize) {
        self.open(Level::Binds, selected);
        self.binds = Some(binds);
        self.bind_tab = 0;
    }

    /// Opens the Keybindings level on `binds` with nothing beneath it (`--binds`): `up` gives None.
    pub fn open_binds_alone(&mut self, binds: Binds) {
        self.stack.clear();
        self.level = Level::Binds;
        self.question = None;
        self.binds = Some(binds);
        self.bind_tab = 0;
        self.rev += 1;
    }

    /// Drops the bindings held: what leaving the Keybindings level, by any way, does.
    fn drop_binds(&mut self) {
        self.binds = None;
        self.bind_tab = 0;
    }

    fn category_row(&self, c: usize) -> Option<ToolRow> {
        let category = self.catalog.categories.get(c)?;
        Some(ToolRow { id: RowId::Category(c), icon: Some(category.icon), text: category.name.clone(), trail: Trail::Chevron })
    }

    /// `row` as a search candidate: its name, its category's words and its history key.
    pub fn hit_row(&self, row: &ToolRow) -> ToolHitRow {
        let key = match row.id {
            RowId::Entry(e) => self.catalog.entries.get(e).map(|e| e.key.clone()),
            RowId::Choice(e, k) => match self.catalog.entries.get(e).map(|e| &e.choices) {
                // A dynamic choice is never recorded: nothing to rank it by.
                Some(Choices::Fixed(list)) => list.get(k).map(|c| self.catalog.choice_key(e, c)),
                _ => None,
            },
            // A binding is searched by its description, then by its combo and command; never recorded.
            RowId::Bind(i) => {
                let bind = self.binds.as_ref().and_then(|b| b.binds.get(i));
                return ToolHitRow {
                    name: bind.map(|b| b.description.clone()).unwrap_or_default(),
                    path_text: bind.map(|b| format!("{} {}", b.combo, b.command)).unwrap_or_default(),
                    key: String::new(),
                    parent: None,
                    category: None,
                };
            }
            RowId::Category(_) | RowId::Prompt(_) => None,
        };
        ToolHitRow { name: row.text.clone(), path_text: String::new(), key: key.unwrap_or_default(), parent: None, category: None }
    }

    /// The question a pending `row` shows: `<name>? ⏎` (the icon is the row's own), a choice of a
    /// level `<entry> · <choice>? ⏎` (a flat row's text already names its entry).
    pub fn question_text(&self, row: &ToolRow) -> String {
        match (row.id, &row.trail) {
            (RowId::Choice(e, _), Trail::None) => {
                format!("{} · {}? ⏎", self.catalog.entries.get(e).map_or("", |e| e.name.as_str()), row.text)
            }
            _ => format!("{}? ⏎", row.text),
        }
    }

    /// `Tools`, `Tools › <category>`, `Tools › <category> › <entry>`.
    pub fn breadcrumb(&self) -> String {
        let mut parts = vec!["Tools".to_string()];
        let entry = match self.level {
            Level::Root => None,
            Level::Category(c) => {
                parts.extend(self.catalog.categories.get(c).map(|c| c.name.clone()));
                None
            }
            Level::Choices { entry } | Level::Prompt { entry } => Some(entry),
            Level::Binds => {
                parts.push("Keybindings".to_string());
                None
            }
        };
        if let Some(e) = entry.and_then(|e| self.catalog.entries.get(e)) {
            parts.extend(e.category.and_then(|c| self.catalog.categories.get(c)).map(|c| c.name.clone()));
            parts.push(e.name.clone());
            // A prompt after a choice names it: `Tools › Net › Scan › Quick`.
            parts.extend(self.asked.clone().filter(|_| matches!(self.level, Level::Prompt { .. })));
        }
        parts.join(PATH_JOIN)
    }

    /// The reads of every entry's `state`, in file order, or none.
    pub fn state_job(&self, config: &ToolsConfig) -> Option<Job> {
        let jobs: Vec<StateJob> = self
            .catalog
            .entries
            .iter()
            .enumerate()
            .filter_map(|(entry, e)| match e.kind {
                EntryKind::User(i) => config.entries.get(i).filter(|c| !c.state.is_empty()).map(|c| StateJob {
                    entry,
                    position: c.position,
                    argv: c.state.clone(),
                }),
                EntryKind::Builtin(_) => None,
            })
            .collect();
        (!jobs.is_empty()).then_some(Job::States(jobs, Counts::default()))
    }

    /// The state of `entry`, read: a switch on its row (None: unknown, no switch).
    pub fn adopt_state(&mut self, entry: usize, on: Option<bool>) {
        if let Some(slot) = self.states.get_mut(entry) {
            *slot = on;
            self.rev += 1;
        }
    }

    pub fn state_of(&self, entry: usize) -> Option<bool> {
        self.states.get(entry).copied().flatten()
    }

    /// Back to the root with nothing open or pending (the `/` prefix jumps in at the root).
    pub fn reset(&mut self) {
        self.stack.clear();
        self.level = Level::Root;
        self.drop_binds();
        self.question = None;
        self.dynamic = None;
        self.reading = false;
        self.token += 1;
        self.rev += 1;
    }

    /// Drops the choices read the open level waits for: its late delivery is stale.
    pub fn cancel_read(&mut self) {
        self.reading = false;
        self.token += 1;
    }

    /// Opens the level of `row` (`selected`: the row's index, restored by `up`).
    fn open(&mut self, level: Level, selected: usize) {
        self.stack.push((self.level, selected));
        self.level = level;
        self.question = None;
        self.rev += 1;
    }

    /// Goes up one level: the selection to restore, or None at the root. A choices level that is
    /// left drops its lines and its token (a late delivery is stale).
    pub fn up(&mut self) -> Option<usize> {
        let (level, selected) = self.stack.pop()?;
        if matches!(self.level, Level::Choices { .. }) {
            self.dynamic = None;
            self.reading = false;
            self.token += 1;
        }
        if self.level == Level::Binds {
            self.drop_binds();
        }
        self.level = level;
        self.question = None;
        self.rev += 1;
        Some(selected)
    }

    /// Opens the choices of `entry`, a `choices_cmd` one or the wallpaper's with the read to start.
    fn drill_choices(&mut self, config: &ToolsConfig, entry: usize, selected: usize) -> Step {
        self.open(Level::Choices { entry }, selected);
        self.dynamic = None;
        self.reading = false;
        self.token += 1;
        self.rev += 1;
        let Some(e) = self.catalog.entries.get(entry) else { return Step::Drill(None) };
        let job = match (&e.choices, e.kind) {
            (Choices::Command, EntryKind::User(i)) => config.entries.get(i).map(|c| {
                self.reading = true;
                Job::Choices { entry, position: c.position, argv: c.choices_cmd.clone(), token: self.token }
            }),
            (Choices::Command, EntryKind::Builtin(b)) if BUILTINS.get(b).is_some_and(|b| b.action == BuiltinAction::Wallpaper) => {
                self.folder.clone().map(|dir| {
                    self.reading = true;
                    Job::Folder { entry, dir, token: self.token }
                })
            }
            _ => None,
        };
        Step::Drill(job)
    }

    /// Enter on `row` at `now` (`selected`: its index, for `up`). A confirm entry or choice asks
    /// first (`session::ask`: the second activation counts from 0.4 s to 3 s).
    pub fn enter(&mut self, config: &ToolsConfig, row: RowId, selected: usize, now: Instant) -> Step {
        match row {
            RowId::Category(c) => {
                self.open(Level::Category(c), selected);
                Step::Drill(None)
            }
            RowId::Entry(e) => {
                let Some(entry) = self.catalog.entries.get(e) else { return Step::Drill(None) };
                if matches!(entry.kind, EntryKind::Builtin(b) if BUILTINS.get(b).is_some_and(|b| b.action == BuiltinAction::Binds)) {
                    self.question = None;
                    return Step::Binds(self.through_category(e, selected));
                }
                if !matches!(entry.choices, Choices::None) {
                    let selected = self.through_category(e, selected);
                    return self.drill_choices(config, e, selected);
                }
                if entry.ask.is_some() {
                    let selected = self.through_category(e, selected);
                    return self.drill_prompt(e, None, selected);
                }
                let action = self.action(e, None, None);
                self.answer(row, entry.confirm, action, now)
            }
            RowId::Choice(e, k) => {
                let Some(entry) = self.catalog.entries.get(e) else { return Step::Drill(None) };
                let Some(choice) = self.choice_lines(e).get(k).cloned() else { return Step::Drill(None) };
                if entry.ask_for(Some(&choice)).is_some() {
                    // From the root's flat search the prompt goes down through the entry's
                    // choices, so Esc lands on them.
                    let selected = if matches!(self.level, Level::Root) {
                        let at = self.through_category(e, selected);
                        self.drill_choices(config, e, at);
                        k
                    } else {
                        selected
                    };
                    return self.drill_prompt(e, Some(choice), selected);
                }
                let confirm = entry.confirm;
                let action = self.action(e, Some(choice), None);
                self.answer(row, confirm, action, now)
            }
            // A prompt's answer is the typed text (`submit`); a binding is shown, never run
            // (docs/features/tools-menu.md, "Keybindings").
            RowId::Prompt(_) | RowId::Bind(_) => Step::Wait,
        }
    }

    /// From the root's flat search an entry of a category goes down through that category, as
    /// the breadcrumb shows: ← and Esc land on it. Returns the selection to restore in the next
    /// level (`selected` when already below the root).
    fn through_category(&mut self, e: usize, selected: usize) -> usize {
        // The panel has no category level (its categories are tabs): Esc lands on the tool's row.
        if self.home.is_some() && self.level == Level::Root {
            return self.position(Level::Root, RowId::Entry(e));
        }
        if let (Level::Root, Some(c)) = (self.level, self.catalog.entries.get(e).and_then(|e| e.category)) {
            // `up` lands on the category's row, the root row the entry is reached through.
            let from = self.position(Level::Root, RowId::Category(c));
            self.open(Level::Category(c), from);
            return self.position(Level::Category(c), RowId::Entry(e));
        }
        selected
    }

    /// Opens the prompt of `entry`, after `choice` when it has choices.
    fn drill_prompt(&mut self, entry: usize, choice: Option<String>, selected: usize) -> Step {
        self.open(Level::Prompt { entry }, selected);
        self.asked = choice;
        Step::Drill(None)
    }

    /// Whether the open level is a prompt: the model's query is then the answer, not a filter.
    pub fn prompting(&self) -> bool {
        matches!(self.level, Level::Prompt { .. })
    }

    /// Enter in the prompt with `text`: the action, with the text whole. A blank text runs
    /// nothing. None when no prompt is open.
    pub fn submit(&mut self, text: String) -> Option<Step> {
        let Level::Prompt { entry } = self.level else { return None };
        if text.trim().is_empty() {
            return Some(Step::Wait);
        }
        Some(Step::Run(self.action(entry, self.asked.clone(), Some(text))))
    }

    /// The action of catalog entry `entry`, a built-in's or a user entry's.
    fn action(&self, entry: usize, choice: Option<String>, text: Option<String>) -> ToolAction {
        match self.catalog.entries.get(entry).map(|e| e.kind) {
            Some(EntryKind::Builtin(index)) => ToolAction::Builtin { index, choice, text },
            _ => ToolAction::User { entry, choice, text },
        }
    }

    fn answer(&mut self, row: RowId, confirm: bool, action: ToolAction, now: Instant) -> Step {
        if !confirm {
            self.question = None;
            return Step::Run(action);
        }
        match session::ask(&mut self.question, row, now) {
            Ask::Run => Step::Run(action),
            Ask::Ask => Step::Ask,
            Ask::Wait => Step::Wait,
        }
    }

    /// Whether the question pending is `row`'s.
    pub fn asking(&self, row: RowId) -> bool {
        self.question.as_ref().is_some_and(|(r, _)| *r == row)
    }

    /// Cancels the question (any other key, another row): true when one was pending.
    pub fn cancel(&mut self) -> bool {
        self.question.take().is_some()
    }

    /// The question's instant, when one is pending: the host arms its one timer for it.
    pub fn next_deadline(&self) -> Option<Instant> {
        self.question.as_ref().map(|(_, until)| *until)
    }

    /// True when the question expired at `now` (its row is redrawn).
    pub fn expire(&mut self, now: Instant) -> bool {
        session::expire(&mut self.question, now)
    }

    /// A `choices_cmd` delivery for the open level: false when stale (another token, a level
    /// left). `failed` leaves the level empty (the caller says so).
    pub fn adopt_choices(&mut self, entry: usize, token: u64, lines: Vec<String>, failed: bool) -> bool {
        let waiting = matches!(self.level, Level::Choices { entry: e } if e == entry) && self.reading && token == self.token;
        if !waiting {
            return false;
        }
        self.reading = false;
        self.dynamic = (!failed).then_some((entry, lines));
        self.rev += 1;
        true
    }

    /// The index of `row` among the rows the open level lists (0 when absent).
    pub fn here(&mut self, row: RowId) -> usize {
        let level = self.level;
        self.position(level, row)
    }

    /// The index of `id` among the rows `level` lists (0 when absent).
    fn position(&mut self, level: Level, id: RowId) -> usize {
        let saved = std::mem::replace(&mut self.level, level);
        let at = self.rows().iter().position(|r| r.id == id).unwrap_or(0);
        self.level = saved;
        at
    }

    /// Jumps straight to `entry`'s level (a Mod+Space hit that must ask or drill): its category
    /// with the root above, or the root. The stack holds the row each level came through, so up
    /// lands on it. The caller selects the row.
    pub fn goto_entry(&mut self, entry: usize) {
        self.stack.clear();
        self.level = Level::Root;
        self.drop_binds();
        self.question = None;
        self.cancel_read();
        self.rev += 1;
        if let Some(c) = self.catalog.entries.get(entry).and_then(|e| e.category) {
            let at = self.position(Level::Root, RowId::Category(c));
            self.stack.push((Level::Root, at));
            self.level = Level::Category(c);
        }
    }

    /// Jumps to the choices of `entry`: its category and the root above. Returns the read to
    /// start for a `choices_cmd` entry.
    pub fn goto_choices(&mut self, config: &ToolsConfig, entry: usize) -> Step {
        self.goto_entry(entry);
        let at = self.position(self.level, RowId::Entry(entry));
        self.drill_choices(config, entry, at)
    }
}

#[cfg(test)]
mod tests;
