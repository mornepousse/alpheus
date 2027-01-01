//! The tab glue: the pad opens on the tab last open, and every tab move saves the tab it leaves first.
//!
//! Never: log a name or a text, keep a second unsaved text, or rename a file the user did not ask to move.
//! See: docs/features/notes.md

use crate::disk::fingerprint::Fingerprint;
use crate::disk::keep::{Kept, after_save, opening_model, wants_save};
use crate::disk::moved::Moved;
use crate::disk::store;
use crate::edit::notes::Notes;
use crate::tabs::files::{MAX_TABS, file_of};
use crate::tabs::list::Tabs;
use crate::tabs::messages::{NINE_TABS, NO_CLOSED, NOT_KEPT, NOT_REOPENED, SWITCH_NOT_SAVED};
use crate::tabs::name::{READ_ONLY_NAME, name_of};
use crate::tabs::tab_move::TabMove;
use alpheus_base::log::write as log;
use std::path::Path;

/// What opening the pad gives: the tab showing and the list.
pub struct Opened {
    pub model: Notes,
    pub seen: Fingerprint,
    pub tabs: Tabs,
    /// The file number the state file held: `remember` writes only a change.
    pub tab_read: Option<u8>,
}

/// The tab list read from `dir`, and the tab to show: the kept tab if a close could not save it, else the
/// one last open, else tab 1. The names of the other tabs come from the start of their files.
pub fn open_tabs(dir: &Path, kept: Option<&Kept>) -> Opened {
    let numbers = store::list(dir);
    let tab_read = store::read_current(dir);
    let mut tabs = Tabs::listed(&numbers, kept.map(|k| k.number).or(tab_read));
    if let Some(k) = kept.filter(|k| !tabs.list().iter().any(|t| t.number == k.number)) {
        // A new tab whose close save failed has no file: it comes back at its number with its text.
        let at = tabs.insert(k.number);
        tabs.select(at);
    }
    let current = tabs.current();
    tabs.set_pins(&store::read_pins(dir));
    for index in (0..tabs.list().len()).filter(|i| *i != current) {
        let start = tabs.list().get(index).and_then(|t| file_of(t.number)).and_then(|f| store::first_bytes(dir, f));
        match start {
            Some(start) => {
                tabs.refresh(index, name_of(&start), false);
                tabs.refresh_meta(index, &start);
            }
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

/// The current tab's name, summary metadata and read-only state, as its model says now.
fn refresh_current(tabs: &mut Tabs, model: &Notes) {
    let read_only = model.read_only.is_some();
    let text = model.pad.text();
    let name = if read_only && text.is_empty() { READ_ONLY_NAME.to_string() } else { name_of(text) };
    let idx = tabs.current();
    tabs.refresh(idx, name, read_only);
    if !read_only || !text.is_empty() {
        tabs.refresh_meta(idx, text);
    }
}

/// Hydrates full note bodies and exact `#tags`/task counts on demand when the sidebar opens.
pub fn hydrate_sidebar(dir: &Path, tabs: &mut Tabs, current_text: &str) {
    let current = tabs.current();
    tabs.hydrate(current, current_text);
    for index in 0..tabs.list().len() {
        if index == current {
            continue;
        }
        let needs = tabs.list().get(index).is_some_and(|t| t.search_body.is_none() && !t.read_only);
        if !needs {
            continue;
        }
        let file = tabs.list().get(index).and_then(|t| file_of(t.number));
        if let Some(body) = file.and_then(|f| store::load_search_text(dir, f)) {
            tabs.hydrate(index, &body);
        }
    }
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
    let sidebar = std::mem::take(&mut model.sidebar);
    tabs.select(index);
    let file = tabs.current_file();
    *seen = Fingerprint::of(dir, file);
    *model = opening_model(None, tabs.current_number(), *seen, file, || store::load(dir, file));
    model.sidebar = sidebar;
    refresh_current(tabs, model);
}

fn switch_to(model: &mut Notes, seen: &mut Fingerprint, tabs: &mut Tabs, index: usize, dir: &Path) -> Moved {
    if !leave(model, seen, tabs, dir) {
        return Moved::Stayed;
    }
    enter(model, seen, tabs, index, dir);
    Moved::Entered
}

fn save_pins(dir: &Path, tabs: &Tabs) {
    if let Err(e) = store::write_pins(dir, &tabs.pinned_numbers()) {
        log(&format!("notes: pins not saved ({:?})", e.kind()));
    }
}

fn pin_tab(model: &mut Notes, tabs: &mut Tabs, dir: &Path) -> Moved {
    let pinned = tabs.toggle_pin_current();
    save_pins(dir, tabs);
    model.show_message(if pinned { "pinned".to_string() } else { "unpinned".to_string() });
    Moved::Stayed
}

/// Does what a tab key asked.
pub fn tab_move(model: &mut Notes, seen: &mut Fingerprint, tabs: &mut Tabs, m: TabMove, dir: &Path) -> Moved {
    let target = match m {
        TabMove::Next => Some(tabs.next()),
        TabMove::Prev => Some(tabs.prev()),
        TabMove::Jump(n) => tabs.jump(n),
        TabMove::Select(index) => (index < tabs.list().len()).then_some(index),
        TabMove::Pin => return pin_tab(model, tabs, dir),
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
        if tabs.current_pinned() {
            tabs.set_pins(&[]);
            save_pins(dir, tabs);
        }
        enter(model, seen, tabs, 0, dir);
        return Moved::Entered;
    }
    let had_pins = !tabs.pinned_numbers().is_empty();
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
    if had_pins {
        save_pins(dir, tabs);
    }
    let shown = index.min(tabs.list().len().saturating_sub(1));
    enter(model, seen, tabs, shown, dir);
    Moved::Entered
}

/// Follows a `[[Note Title]]` wiki link: switches to an existing matching tab, or opens a new tab
/// seeded with `# <target>\n\n` when fewer than nine tabs exist.
pub fn follow_link(model: &mut Notes, seen: &mut Fingerprint, tabs: &mut Tabs, target: &str, dir: &Path) -> Moved {
    let clean_target = crate::text::clean::clean(target);
    let title = clean_target.trim();
    if title.is_empty() {
        return Moved::Stayed;
    }
    if let Some(index) = tabs.find_by_title(title) {
        return if index == tabs.current() {
            model.cancel_confirm();
            Moved::Stayed
        } else {
            switch_to(model, seen, tabs, index, dir)
        };
    }
    if new_tab(model, seen, tabs, dir, false) != Moved::Entered {
        return Moved::Stayed;
    }
    let header = format!("# {title}\n\n");
    let _ = model.pad.insert(&header);
    model.dirty = true;
    refresh_current(tabs, model);
    Moved::Entered
}

/// Remembers the tab showing for the next open, only when it is not what the state file held.
pub fn remember(tabs: &Tabs, tab_read: Option<u8>, dir: &Path) {
    let number = tabs.current_number();
    if Some(number) != tab_read
        && let Err(e) = store::write_current(dir, number)
    {
        log(&format!("notes: last tab not remembered ({:?})", e.kind()));
    }
}
