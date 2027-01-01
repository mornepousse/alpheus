//! Key handling for the contextual actions palette (`Ctrl+K`) and the collapsible notebook
//! sidebar (`Ctrl+\`, `Ctrl+Shift+F`), plus palette-triggered pure edits.
//!
//! Never: panic, log, touch the disk, or name `Tabs`.
//! See: docs/features/notes.md

use crate::edit::keys::NoteKey;
use crate::edit::motion::Motion;
use crate::edit::notes::Notes;
use crate::edit::notes_outcome::NotesOutcome;
use crate::edit::palette::{ActionMenuAction, ActionMenuContext, ActionMenuState, filtered_items};
use crate::edit::sidebar::{SmartFilter, filtered_indices};
use crate::edit::undo::EditKind;
use crate::tabs::tab::Tab;
use crate::tabs::tab_move::TabMove;
use crate::text::lines::offset_at;
use crate::text::lists::checklist_counts;
use crate::text::marks::line_around;
use crate::text::math;
use crate::text::spans::wiki_link_at;
use crate::text::summary::remove_checked_items;
use alpheus_common::exec::executor::MAX_INPUT;

impl Notes {
    /// Snapshot of current pad state used to build the contextual `Ctrl+K` action list.
    pub fn palette_context(&self, current_pinned: bool) -> ActionMenuContext {
        let text = self.pad.text();
        let (done, total) = checklist_counts(text);
        let has_math = math::evaluate_line(text, self.pad.caret()).is_some();
        let has_fold = self.can_fold_at_caret();
        let has_wiki_link = self.wiki_link_at_caret().is_some();
        ActionMenuContext {
            pinned: current_pinned,
            sidebar_open: self.sidebar.open,
            read_only: self.read_only.is_some(),
            has_checklist: total > 0,
            has_checked: done > 0,
            has_math,
            has_fold,
            has_wiki_link,
            has_text: !text.is_empty(),
        }
    }

    /// Wiki-link target under the caret (or the lone wiki link on the caret's line).
    pub(super) fn wiki_link_at_caret(&self) -> Option<String> {
        let text = self.pad.text();
        let range = line_around(text, self.pad.caret());
        let line = text.get(range.clone())?;
        let col = self.pad.caret().saturating_sub(range.start);
        wiki_link_at(line, col).map(str::to_string)
    }

    /// Wiki-link target under visible cell `(row, column)` (for `Ctrl+click`).
    pub fn wiki_link_at_cell(&self, row: usize, column: u16) -> Option<String> {
        let ls = self.visible_lines(self.width);
        let at = offset_at(self.pad.text(), &ls, self.top.saturating_add(row), column);
        let text = self.pad.text();
        let range = line_around(text, at);
        let line = text.get(range.clone())?;
        wiki_link_at(line, at.saturating_sub(range.start)).map(str::to_string)
    }

    /// `Ctrl+O`: follows the wiki link under the caret (or lone link on the line).
    pub(super) fn follow_link(&self) -> NotesOutcome {
        match self.wiki_link_at_caret() {
            Some(target) => NotesOutcome::FollowLink(target),
            None => NotesOutcome::Nothing,
        }
    }

    /// Opens or closes the contextual actions palette (`Ctrl+K`).
    pub(super) fn toggle_palette(&mut self) -> NotesOutcome {
        if self.palette.take().is_some() {
            return NotesOutcome::Redraw;
        }
        self.find = None;
        self.palette = Some(ActionMenuState::default());
        NotesOutcome::Redraw
    }

    /// Toggles the collapsible notebook sidebar (`Ctrl+\`).
    pub(super) fn toggle_sidebar(&mut self) -> NotesOutcome {
        self.palette = None;
        if self.sidebar.open {
            self.sidebar.close();
            NotesOutcome::Sidebar { open: false, focus_search: false }
        } else {
            self.sidebar.open = true;
            self.sidebar.focused = false;
            NotesOutcome::Sidebar { open: true, focus_search: false }
        }
    }

    /// Opens the sidebar and focuses its global search box (`Ctrl+Shift+F`).
    pub(super) fn open_global_search(&mut self) -> NotesOutcome {
        self.palette = None;
        self.find = None;
        self.sidebar.open = true;
        self.sidebar.focused = true;
        NotesOutcome::Sidebar { open: true, focus_search: true }
    }

    /// Handles keys while the contextual actions palette (`Ctrl+K`) is open.
    pub(super) fn key_in_palette(&mut self, k: NoteKey, current_pinned: bool) -> NotesOutcome {
        let ctx = self.palette_context(current_pinned);
        match k {
            NoteKey::Escape | NoteKey::ActionMenu => {
                self.palette = None;
                NotesOutcome::Redraw
            }
            NoteKey::Move { to: Motion::Down, .. } | NoteKey::Tab => {
                let count = self.palette.as_ref().map_or(0, |p| filtered_items(ctx, &p.query).len());
                if let Some(p) = self.palette.as_mut() {
                    p.step(count, true);
                }
                NotesOutcome::Redraw
            }
            NoteKey::Move { to: Motion::Up, .. } | NoteKey::Unindent => {
                let count = self.palette.as_ref().map_or(0, |p| filtered_items(ctx, &p.query).len());
                if let Some(p) = self.palette.as_mut() {
                    p.step(count, false);
                }
                NotesOutcome::Redraw
            }
            NoteKey::Char(c) => {
                if self.palette.as_mut().is_some_and(|p| p.push_char(c)) {
                    NotesOutcome::Redraw
                } else {
                    NotesOutcome::Nothing
                }
            }
            NoteKey::Backspace => {
                if self.palette.as_mut().is_some_and(|p| p.pop_char()) {
                    NotesOutcome::Redraw
                } else {
                    NotesOutcome::Nothing
                }
            }
            NoteKey::Enter => {
                let chosen = self.palette.take().and_then(|p| {
                    let items = filtered_items(ctx, &p.query);
                    items.get(p.selected).copied()
                });
                match chosen {
                    Some(item) => self.run_palette_action(item.action),
                    None => NotesOutcome::Redraw,
                }
            }
            _ => NotesOutcome::Nothing,
        }
    }

    fn run_palette_action(&mut self, action: ActionMenuAction) -> NotesOutcome {
        match action {
            ActionMenuAction::TogglePin => NotesOutcome::Tabs(TabMove::Pin),
            ActionMenuAction::ToggleSidebar => self.toggle_sidebar(),
            ActionMenuAction::GlobalSearch => self.open_global_search(),
            ActionMenuAction::SortChecked => self.sort_checked(),
            ActionMenuAction::RemoveChecked => self.remove_checked(),
            ActionMenuAction::EvalMath => self.eval_math(),
            ActionMenuAction::ToggleFold => self.toggle_fold(),
            ActionMenuAction::FollowLink => self.follow_link(),
            ActionMenuAction::CopyWholeNote => self.copy_whole_note(),
            ActionMenuAction::NewNote => NotesOutcome::Tabs(TabMove::New),
            ActionMenuAction::CloseNote => self.close_tab(false),
            ActionMenuAction::ReopenNote => NotesOutcome::Tabs(TabMove::Reopen),
        }
    }

    /// Handles keys while the notebook sidebar search/list has keyboard focus.
    pub(super) fn key_in_sidebar(&mut self, k: NoteKey, tabs: &[Tab]) -> NotesOutcome {
        let matches = filtered_indices(tabs, &self.sidebar.filter, &self.sidebar.query);
        self.sidebar.clamp_selection(matches.len());
        match k {
            NoteKey::Escape => {
                if !self.sidebar.query.is_empty() {
                    self.sidebar.query.clear();
                    self.sidebar.selected = 0;
                } else if self.sidebar.filter != SmartFilter::All {
                    self.sidebar.filter = SmartFilter::All;
                    self.sidebar.selected = 0;
                } else {
                    self.sidebar.focused = false;
                }
                NotesOutcome::Redraw
            }
            NoteKey::ToggleSidebar => self.toggle_sidebar(),
            NoteKey::GlobalSearch => {
                self.sidebar.focused = false;
                NotesOutcome::Redraw
            }
            NoteKey::ActionMenu => self.toggle_palette(),
            NoteKey::PinTab => NotesOutcome::Tabs(TabMove::Pin),
            NoteKey::NewTab => {
                self.sidebar.focused = false;
                NotesOutcome::Tabs(TabMove::New)
            }
            NoteKey::ReopenTab => {
                self.sidebar.focused = false;
                NotesOutcome::Tabs(TabMove::Reopen)
            }
            NoteKey::Tab => {
                self.sidebar.cycle_filter(tabs, true);
                NotesOutcome::Redraw
            }
            NoteKey::Unindent => {
                self.sidebar.cycle_filter(tabs, false);
                NotesOutcome::Redraw
            }
            NoteKey::Move { to: Motion::Down, .. } => {
                self.sidebar.step(matches.len(), true);
                NotesOutcome::Redraw
            }
            NoteKey::Move { to: Motion::Up, .. } => {
                self.sidebar.step(matches.len(), false);
                NotesOutcome::Redraw
            }
            NoteKey::Char(c) => {
                if self.sidebar.push_char(c) {
                    NotesOutcome::Redraw
                } else {
                    NotesOutcome::Nothing
                }
            }
            NoteKey::Backspace => {
                if self.sidebar.pop_char() {
                    NotesOutcome::Redraw
                } else {
                    NotesOutcome::Nothing
                }
            }
            NoteKey::Enter => {
                self.sidebar.focused = false;
                if let Some(&tab_idx) = matches.get(self.sidebar.selected) {
                    NotesOutcome::Tabs(TabMove::Select(tab_idx))
                } else {
                    NotesOutcome::Redraw
                }
            }
            _ => NotesOutcome::Nothing,
        }
    }

    /// Removes all `[x] ` checklist items and their indented children as one undo step.
    pub(super) fn remove_checked(&mut self) -> NotesOutcome {
        if self.read_only.is_some() {
            return self.refuse();
        }
        let Some(cleaned) = remove_checked_items(self.pad.text()) else {
            return NotesOutcome::Nothing;
        };
        let before = self.snap();
        self.unfold_all();
        let caret = self.pad.caret().min(cleaned.len());
        self.pad.restore(cleaned, caret, None);
        self.undo.record(before, EditKind::Boundary);
        self.dirty = true;
        self.follow_caret();
        NotesOutcome::Redraw
    }

    /// Copies the entire note text via the configured copy command (bounded by `MAX_INPUT`).
    fn copy_whole_note(&mut self) -> NotesOutcome {
        let text = self.pad.text();
        if text.is_empty() {
            return NotesOutcome::Nothing;
        }
        if text.len() > MAX_INPUT {
            self.message = Some("note too large to copy".to_string());
            return NotesOutcome::Redraw;
        }
        NotesOutcome::Copy { text: text.to_string(), cut: false }
    }
}
