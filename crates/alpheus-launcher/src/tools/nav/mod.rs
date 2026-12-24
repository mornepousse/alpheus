//! The Tools menu's levels, rows and confirmation question: what each level lists, what Enter does,
//! how the question is asked and expires. Pure: no thread, no command, no log; the model owns the
//! query and the selection, the host runs the jobs.

pub mod counts;
pub mod job;
pub mod level;
pub mod row_id;
pub mod state_job;
pub mod step;
pub mod tool_action;
pub mod tool_row;
pub mod trail;

use crate::matching::tool_hit_row::ToolHitRow;
use crate::tools::binds::Binds;
use crate::tools::catalog::Catalog;
use crate::tools::catalog::blocked::Blocked;
use crate::tools::catalog::builtin::builtin_action::BuiltinAction;
use crate::tools::catalog::builtin::table::BUILTINS;
use crate::tools::catalog::choices::Choices;
use crate::tools::catalog::entry_kind::EntryKind;
use crate::tools::nav::level::Level;
use crate::tools::nav::row_id::RowId;
use crate::tools::nav::tool_row::ToolRow;
use crate::tools::nav::trail::Trail;
#[cfg(test)]
use crate::tools::panel;
use crate::tools::panel::Panel;
use alpheus_bar::launch::confirm::{self, Activation as Ask};
use alpheus_config::tools::tools_config::ToolsConfig;
use std::path::PathBuf;
use std::time::Instant;
mod chips;
mod keybindings;
mod panel_state;
mod rows;
mod steps;
#[cfg(test)]
mod tests;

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
            // A built-in's hidden words follow, matched like the category and never drawn.
            let words = match e.kind {
                EntryKind::Builtin(b) => BUILTINS.get(b).map_or("", |b| b.words),
                EntryKind::User(_) => "",
            };
            let path_text = category.map(|c| format!("{c} {text}{}{words}", if words.is_empty() { "" } else { " " })).unwrap_or_default();
            // A dim row says its reason where a ready one names its category.
            let trail = e.blocked.as_ref().map_or_else(|| category.unwrap_or_default().to_string(), |why| why.reason().into_owned());
            flat.push(ToolRow { id, icon: e.icon, text: text.clone(), trail: Trail::Category(trail) });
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
}
