//! The tab glue: the pad opens on the tab last open, and every tab move saves the tab it leaves first.
//!
//! Never: log a name or a text, keep a second unsaved text, or rename a file the user did not ask to move.
//! See: docs/features/notes.md

use super::app::{Fingerprint, Kept, after_save, opening_model, wants_save};
use super::model::Notes;
use super::store;
use super::surface::OpenNotes;
use super::tabs::{MAX_TABS, NINE_TABS, NO_CLOSED, NOT_KEPT, NOT_REOPENED, READ_ONLY_NAME, SWITCH_NOT_SAVED, TabMove, Tabs};
use super::tabs::{file_of, name_of};
use alpheus_base::log::write as log;
use std::path::Path;

/// What opening the pad gives: the tab showing and the list.
pub(super) struct Opened {
    pub(super) model: Notes,
    pub(super) seen: Fingerprint,
    pub(super) tabs: Tabs,
    /// The file number the state file held: `remember` writes only a change.
    pub(super) tab_read: Option<u8>,
}

/// Whether a tab move changed the tab showing (the caller then resets what belongs to the old one).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Moved {
    Stayed,
    Entered,
}

/// The tab list read from `dir`, and the tab to show: the kept tab if a close could not save it, else the
/// one last open, else tab 1. The names of the other tabs come from the start of their files.
pub(super) fn open_tabs(dir: &Path, kept: Option<&Kept>) -> Opened {
    let numbers = store::list(dir);
    let tab_read = store::read_current(dir);
    let mut tabs = Tabs::listed(&numbers, kept.map(|k| k.number).or(tab_read));
    if let Some(k) = kept.filter(|k| !tabs.list().iter().any(|t| t.number == k.number)) {
        // A new tab whose close save failed has no file: it comes back at its number with its text.
        let at = tabs.insert(k.number);
        tabs.select(at);
    }
    let current = tabs.current();
    for index in (0..tabs.list().len()).filter(|i| *i != current) {
        let start = tabs.list().get(index).and_then(|t| file_of(t.number)).and_then(|f| store::first_bytes(dir, f));
        match start {
            Some(start) => tabs.refresh(index, name_of(&start), false),
            None => tabs.refresh(index, READ_ONLY_NAME.to_string(), true),
        }
    }
    let number = tabs.current_number();
    let file = tabs.current_file();
    let seen = Fingerprint::of(dir, file);
    let model = opening_model(kept, number, seen, file, || store::load(dir, file));
    refresh_current(&mut tabs, &model);
    Opened { model, seen, tabs, tab_read }
}

/// The current tab's name and read-only state, as its model says now.
fn refresh_current(tabs: &mut Tabs, model: &Notes) {
    let read_only = model.read_only.is_some();
    let text = model.pad.text();
    let name = if read_only && text.is_empty() { READ_ONLY_NAME.to_string() } else { name_of(text) };
    tabs.refresh(tabs.current(), name, read_only);
}

/// Saves the tab showing before it is left; false (the tab stays) when the save failed.
fn leave(model: &mut Notes, seen: &mut Fingerprint, tabs: &mut Tabs, dir: &Path) -> bool {
    if wants_save(model) {
        let result = store::save(dir, tabs.current_file(), model.pad.text());
        if let Err(e) = &result {
            log(&format!("notes: not saved ({:?})", e.kind()));
        }
        after_save(model, &result);
        if result.is_err() {
            model.show_message(SWITCH_NOT_SAVED.to_string());
            return false;
        }
        *seen = Fingerprint::of(dir, tabs.current_file());
    }
    refresh_current(tabs, model);
    true
}

/// Shows the tab at `index`, read from its file as it is now (absent: empty).
fn enter(model: &mut Notes, seen: &mut Fingerprint, tabs: &mut Tabs, index: usize, dir: &Path) {
    tabs.select(index);
    let file = tabs.current_file();
    *seen = Fingerprint::of(dir, file);
    *model = opening_model(None, tabs.current_number(), *seen, file, || store::load(dir, file));
    refresh_current(tabs, model);
}

fn switch_to(model: &mut Notes, seen: &mut Fingerprint, tabs: &mut Tabs, index: usize, dir: &Path) -> Moved {
    if !leave(model, seen, tabs, dir) {
        return Moved::Stayed;
    }
    enter(model, seen, tabs, index, dir);
    Moved::Entered
}

/// Does what a tab key asked.
pub(super) fn tab_move(model: &mut Notes, seen: &mut Fingerprint, tabs: &mut Tabs, m: TabMove, dir: &Path) -> Moved {
    let target = match m {
        TabMove::Next => Some(tabs.next()),
        TabMove::Prev => Some(tabs.prev()),
        TabMove::Jump(n) => tabs.jump(n),
        TabMove::New => return new_tab(model, seen, tabs, dir, false),
        TabMove::Reopen => return new_tab(model, seen, tabs, dir, true),
        TabMove::Close => return close_tab(model, seen, tabs, dir),
    };
    match target {
        Some(index) if index != tabs.current() => switch_to(model, seen, tabs, index, dir),
        _ => {
            model.cancel_confirm();
            Moved::Stayed
        }
    }
}

/// A new tab at the next free number: empty, or (`reopen`) the closed tab's file moved to it.
fn new_tab(model: &mut Notes, seen: &mut Fingerprint, tabs: &mut Tabs, dir: &Path, reopen: bool) -> Moved {
    let Some(number) = tabs.new_number().filter(|_| tabs.list().len() < MAX_TABS) else {
        model.show_message(NINE_TABS.to_string());
        return Moved::Stayed;
    };
    if !leave(model, seen, tabs, dir) {
        return Moved::Stayed;
    }
    if reopen && let Err(e) = store::reopen(dir, number) {
        if e.kind() == std::io::ErrorKind::NotFound {
            model.show_message(NO_CLOSED.to_string());
        } else {
            log(&format!("notes: closed tab not reopened ({:?})", e.kind()));
            model.show_message(NOT_REOPENED.to_string());
        }
        return Moved::Stayed;
    }
    let at = tabs.insert(number);
    enter(model, seen, tabs, at, dir);
    Moved::Entered
}

/// Closes the tab showing: saved, its file set aside in the closed slot, the later tabs one number
/// down. The only tab is emptied, not removed.
fn close_tab(model: &mut Notes, seen: &mut Fingerprint, tabs: &mut Tabs, dir: &Path) -> Moved {
    let single = tabs.list().len() == 1;
    if model.read_only.is_some() || (single && model.pad.text().is_empty()) {
        return Moved::Stayed;
    }
    if !leave(model, seen, tabs, dir) {
        return Moved::Stayed;
    }
    let index = tabs.current();
    // A tab with text is set aside; an empty one never replaces the slot (a 0-byte file is removed, a
    // file changed behind the pad is set aside, no file is nothing to keep).
    let file = tabs.current_file();
    let text = model.pad.text();
    let kept = if text.is_empty() {
        store::close_empty(dir, file)
    } else {
        // A file that vanished behind the pad: its text still goes to the slot, never lost.
        store::set_aside(dir, file).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { store::keep_text(dir, text) } else { Err(e) })
    };
    if let Err(e) = kept
        && e.kind() != std::io::ErrorKind::NotFound
    {
        log(&format!("notes: closed tab not kept ({:?})", e.kind()));
        model.show_message(NOT_KEPT.to_string());
        return Moved::Stayed;
    }
    if single {
        enter(model, seen, tabs, 0, dir);
        return Moved::Entered;
    }
    let plan = tabs.close_plan(index);
    tabs.remove(index);
    let (done, failed) = store::renumber(dir, &plan);
    for (from, to) in plan.iter().take(done) {
        tabs.renumbered(*from, *to);
    }
    if let Some(kind) = failed {
        log(&format!("notes: tabs not renumbered ({kind:?})"));
    }
    // Tab 1 is always there: a read-only tab 2 that stayed leaves the file of tab 1 free.
    if !tabs.list().iter().any(|t| t.number == 1) {
        tabs.insert(1);
    }
    let shown = index.min(tabs.list().len().saturating_sub(1));
    enter(model, seen, tabs, shown, dir);
    Moved::Entered
}

/// Remembers the tab showing for the next open, only when it is not what the state file held.
pub(super) fn remember(tabs: &Tabs, tab_read: Option<u8>, dir: &Path) {
    let number = tabs.current_number();
    if Some(number) != tab_read
        && let Err(e) = store::write_current(dir, number)
    {
        log(&format!("notes: last tab not remembered ({:?})", e.kind()));
    }
}

impl OpenNotes {
    /// Applies a tab key: the old tab's pending paste and save clock go with it.
    pub(super) fn tab_move(&mut self, m: TabMove, dir: &Path) {
        if tab_move(&mut self.model, &mut self.seen, &mut self.tabs, m, dir) == Moved::Entered {
            self.stop_paste();
            self.fit_model();
        }
        if !self.model.dirty {
            self.dirty_since = None;
        }
    }
}

#[cfg(test)]
mod tests;
