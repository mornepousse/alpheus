//! The tab glue's tests: opening, switching, new, reopen and remembering, on a temporary directory.

use crate::disk::fingerprint::Fingerprint;
use crate::disk::keep::Kept;
use crate::disk::moved::Moved;
use crate::disk::switch::{Opened, open_tabs, remember, tab_move};
use crate::edit::keys::NoteKey;
use crate::tabs::files::{CLOSED, CURRENT, FIRST, file_of};
use crate::tabs::list::Tabs;
use crate::tabs::messages::{NINE_TABS, NO_CLOSED, NOT_KEPT, SWITCH_NOT_SAVED};
use crate::tabs::name::READ_ONLY_NAME;
use crate::tabs::tab_move::TabMove;
use alpheus_base::files::state_file::write_private;
use alpheus_common::temp_path::TempPath;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::path::PathBuf;

/// A state directory (0700) holding `files`.
fn state(t: &TempPath, files: &[(&str, &str)]) -> PathBuf {
    let dir = t.join("alpheus");
    write_private(&dir, "seed", b"").unwrap();
    std::fs::remove_file(dir.join("seed")).unwrap();
    for (name, text) in files {
        write_private(&dir, name, text.as_bytes()).unwrap();
    }
    dir
}

fn read(dir: &Path, file: &str) -> Option<String> {
    std::fs::read_to_string(dir.join(file)).ok()
}

fn open(dir: &Path) -> Opened {
    open_tabs(dir, None)
}

fn numbers(o: &Opened) -> Vec<u8> {
    o.tabs.list().iter().map(|t| t.number).collect()
}

fn mv(o: &mut Opened, m: TabMove, dir: &Path) -> Moved {
    tab_move(&mut o.model, &mut o.seen, &mut o.tabs, m, dir)
}

fn type_str(o: &mut Opened, s: &str) {
    for c in s.chars() {
        o.model.key(NoteKey::Char(c));
    }
}

#[test]
fn the_pad_opens_on_the_remembered_tab() {
    let t = TempPath::dir("sw-remembered");
    let dir = state(&t, &[(FIRST, "courses"), ("notes-3.txt", "# todo"), (CURRENT, "3\n")]);
    let o = open(&dir);
    assert_eq!(o.tabs.current_number(), 3);
    assert_eq!(o.model.pad.text(), "# todo");
    assert_eq!(o.tabs.list().first().map(|t| t.name.as_str()), Some("courses"));
    assert_eq!(o.tab_read, Some(3));
}

#[test]
fn a_bad_state_file_opens_tab_one() {
    let t = TempPath::dir("sw-bad-state");
    for bad in [None, Some("x"), Some("0"), Some("5")] {
        let dir = state(&t, &[(FIRST, "courses"), ("notes-2.txt", "todo")]);
        let _ = std::fs::remove_file(dir.join(CURRENT));
        if let Some(b) = bad {
            write_private(&dir, CURRENT, b.as_bytes()).unwrap();
        }
        assert_eq!(open(&dir).tabs.current_number(), 1, "{bad:?}");
    }
    let dir = state(&t, &[(FIRST, "courses")]);
    let _ = std::fs::remove_file(dir.join(CURRENT));
    std::os::unix::fs::symlink("/nonexistent", dir.join(CURRENT)).unwrap();
    assert_eq!(open(&dir).tabs.current_number(), 1);
}

#[test]
fn the_kept_tab_wins_over_the_state_file() {
    let t = TempPath::dir("sw-kept");
    let dir = state(&t, &[(FIRST, "courses"), ("notes-3.txt", "old"), (CURRENT, "1\n")]);
    let kept = Kept { text: "kept todo".to_string(), seen: Fingerprint::of(&dir, "notes-3.txt"), number: 3 };
    let o = open_tabs(&dir, Some(&kept));
    assert_eq!(o.tabs.current_number(), 3);
    assert_eq!(o.model.pad.text(), "kept todo");
    assert!(o.model.dirty);
}

#[test]
fn a_kept_new_tab_comes_back() {
    let t = TempPath::dir("sw-kept-new");
    let dir = state(&t, &[(FIRST, "courses")]);
    let kept = Kept { text: "kept qa".to_string(), seen: Fingerprint::of(&dir, "notes-4.txt"), number: 4 };
    let o = open_tabs(&dir, Some(&kept));
    assert_eq!(numbers(&o), vec![1, 4]);
    assert_eq!(o.tabs.current_number(), 4);
    assert_eq!(o.model.pad.text(), "kept qa");
}

#[test]
fn a_kept_text_opens_its_own_tab_only() {
    let t = TempPath::dir("sw-kept-other");
    let dir = state(&t, &[(FIRST, "courses"), ("notes-2.txt", "todo"), (CURRENT, "1\n")]);
    let kept = Kept { text: "kept qa".to_string(), seen: Fingerprint::of(&dir, "notes-2.txt"), number: 2 };
    let o = open_tabs(&dir, Some(&kept));
    assert_eq!(o.tabs.current_number(), 2);
    assert_eq!(o.model.pad.text(), "kept qa");
}

#[test]
fn a_switch_saves_then_loads() {
    let t = TempPath::dir("sw-saves");
    let dir = state(&t, &[(FIRST, "courses"), ("notes-2.txt", "todo")]);
    let mut o = open(&dir);
    type_str(&mut o, "!");
    assert!(o.model.dirty);
    assert_eq!(mv(&mut o, TabMove::Next, &dir), Moved::Entered);
    assert_eq!(read(&dir, FIRST).as_deref(), Some("courses!"));
    assert_eq!(o.model.pad.text(), "todo");
    assert_eq!(o.tabs.current_number(), 2);
}

#[test]
fn a_failed_save_refuses_the_switch() {
    let t = TempPath::dir("sw-refuse");
    let dir = state(&t, &[(FIRST, "courses"), ("notes-2.txt", "todo")]);
    let mut o = open(&dir);
    type_str(&mut o, "!");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500)).unwrap();
    let moved = mv(&mut o, TabMove::Next, &dir);
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(moved, Moved::Stayed);
    assert_eq!(o.tabs.current_number(), 1);
    assert!(o.model.save_failed);
    assert_eq!(o.model.message(), Some(SWITCH_NOT_SAVED));
    assert_eq!(o.model.pad.text(), "courses!");
}

#[test]
fn leaving_a_read_only_tab_writes_nothing() {
    let t = TempPath::dir("sw-ro");
    let dir = state(&t, &[(FIRST, "courses")]);
    let target = t.join("outside.txt");
    std::fs::write(&target, "qa").unwrap();
    std::os::unix::fs::symlink(&target, dir.join("notes-2.txt")).unwrap();
    let mut o = open(&dir);
    assert_eq!(mv(&mut o, TabMove::Jump(2), &dir), Moved::Entered);
    assert!(o.model.read_only.is_some());
    // The list shows it read only too.
    assert!(o.tabs.list().get(o.tabs.current()).is_some_and(|t| t.read_only));
    assert_eq!(mv(&mut o, TabMove::Jump(1), &dir), Moved::Entered);
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "qa");
    assert!(std::fs::symlink_metadata(dir.join("notes-2.txt")).unwrap().file_type().is_symlink());
}

#[test]
fn a_tab_removed_while_open_loads_empty() {
    let t = TempPath::dir("sw-removed");
    let dir = state(&t, &[(FIRST, "courses"), ("notes-2.txt", "todo")]);
    let mut o = open(&dir);
    std::fs::remove_file(dir.join("notes-2.txt")).unwrap();
    assert_eq!(mv(&mut o, TabMove::Next, &dir), Moved::Entered);
    assert_eq!(o.model.pad.text(), "");
    assert!(o.model.read_only.is_none());
    type_str(&mut o, "qb");
    assert_eq!(mv(&mut o, TabMove::Prev, &dir), Moved::Entered);
    assert_eq!(read(&dir, "notes-2.txt").as_deref(), Some("qb"));
}

#[test]
fn new_tab_needs_no_file() {
    let t = TempPath::dir("sw-new");
    let dir = state(&t, &[(FIRST, "courses")]);
    let mut o = open(&dir);
    assert_eq!(mv(&mut o, TabMove::New, &dir), Moved::Entered);
    assert_eq!(o.tabs.current_number(), 2);
    assert!(!dir.join("notes-2.txt").exists());
    for _ in 0..7 {
        assert_eq!(mv(&mut o, TabMove::New, &dir), Moved::Entered);
    }
    assert_eq!(o.tabs.list().len(), 9);
    assert_eq!(mv(&mut o, TabMove::New, &dir), Moved::Stayed);
    assert_eq!(o.model.message(), Some(NINE_TABS));
}

#[test]
fn an_empty_new_tab_leaves_no_file() {
    let t = TempPath::dir("sw-new-empty");
    let dir = state(&t, &[(FIRST, "courses")]);
    let mut o = open(&dir);
    mv(&mut o, TabMove::New, &dir);
    remember(&o.tabs, o.tab_read, &dir);
    assert!(!dir.join("notes-2.txt").exists());
    assert_eq!(open(&dir).tabs.current_number(), 1);
}

#[test]
fn reopen_brings_the_closed_tab_back() {
    let t = TempPath::dir("sw-reopen");
    let dir = state(&t, &[(FIRST, "courses"), (CLOSED, "todo")]);
    let mut o = open(&dir);
    assert_eq!(mv(&mut o, TabMove::Reopen, &dir), Moved::Entered);
    assert_eq!(o.model.pad.text(), "todo");
    assert_eq!(o.tabs.current_number(), 2);
    assert!(!dir.join(CLOSED).exists());
    assert_eq!(mv(&mut o, TabMove::Reopen, &dir), Moved::Stayed);
    assert_eq!(o.model.message(), Some(NO_CLOSED));
}

#[test]
fn reopen_at_nine_tabs_is_refused() {
    let t = TempPath::dir("sw-reopen-nine");
    let files: Vec<(&str, &str)> = (1..=9).map(|n| (file_of(n).unwrap(), "qa")).chain([(CLOSED, "todo")]).collect();
    let dir = state(&t, &files);
    let mut o = open(&dir);
    assert_eq!(mv(&mut o, TabMove::Reopen, &dir), Moved::Stayed);
    assert_eq!(o.model.message(), Some(NINE_TABS));
    assert!(dir.join(CLOSED).exists());
}

#[test]
fn remember_writes_only_a_change() {
    let t = TempPath::dir("sw-remember");
    let dir = state(&t, &[(FIRST, "courses"), ("notes-2.txt", "todo"), ("notes-3.txt", "qa")]);
    let mut tabs = Tabs::listed(&[2, 3], Some(2));
    remember(&tabs, Some(2), &dir);
    assert!(!dir.join(CURRENT).exists());
    tabs.select(2);
    remember(&tabs, Some(2), &dir);
    assert_eq!(read(&dir, CURRENT).as_deref(), Some("3\n"));
}

#[test]
fn close_sets_aside_and_renumbers() {
    let t = TempPath::dir("sw-close");
    let dir = state(&t, &[(FIRST, "a"), ("notes-2.txt", "b"), ("notes-3.txt", "c")]);
    let mut o = open(&dir);
    assert_eq!(mv(&mut o, TabMove::Close, &dir), Moved::Entered);
    assert_eq!(read(&dir, CLOSED).as_deref(), Some("a"));
    assert_eq!(read(&dir, FIRST).as_deref(), Some("b"));
    assert_eq!(read(&dir, "notes-2.txt").as_deref(), Some("c"));
    assert!(!dir.join("notes-3.txt").exists());
    assert_eq!(o.model.pad.text(), "b");
    assert_eq!(numbers(&o), vec![1, 2]);
}

#[test]
fn closing_the_last_tab_selects_the_new_last() {
    let t = TempPath::dir("sw-close-last");
    let dir = state(&t, &[(FIRST, "a"), ("notes-2.txt", "b"), ("notes-3.txt", "c")]);
    let mut o = open(&dir);
    mv(&mut o, TabMove::Jump(3), &dir);
    assert_eq!(mv(&mut o, TabMove::Close, &dir), Moved::Entered);
    assert_eq!(o.tabs.current(), 1);
    assert_eq!(o.model.pad.text(), "b");
}

#[test]
fn an_edited_tab_is_saved_before_it_is_set_aside() {
    let t = TempPath::dir("sw-close-edit");
    let dir = state(&t, &[(FIRST, "a"), ("notes-2.txt", "b")]);
    let mut o = open(&dir);
    type_str(&mut o, "z");
    mv(&mut o, TabMove::Close, &dir);
    assert_eq!(read(&dir, CLOSED).as_deref(), Some("az"));
}

#[test]
fn closing_an_empty_tab_whose_file_exists_leaves_no_file_behind() {
    let t = TempPath::dir("sw-close-zero");
    let dir = state(&t, &[(FIRST, "a"), ("notes-2.txt", ""), ("notes-3.txt", "c")]);
    let mut o = open(&dir);
    mv(&mut o, TabMove::Jump(2), &dir);
    assert_eq!(mv(&mut o, TabMove::Close, &dir), Moved::Entered);
    assert_eq!(read(&dir, "notes-2.txt").as_deref(), Some("c"), "the next tab took the number");
    assert!(!dir.join("notes-3.txt").exists());
    assert_eq!(numbers(&o), vec![1, 2]);
    assert_eq!(o.model.pad.text(), "c");
}

#[test]
fn an_empty_tab_never_replaces_the_closed_slot() {
    let t = TempPath::dir("sw-close-slot");
    let dir = state(&t, &[(FIRST, "a"), ("notes-2.txt", "b"), ("notes-3.txt", ""), (CLOSED, "A")]);
    let mut o = open(&dir);
    mv(&mut o, TabMove::Jump(3), &dir);
    assert_eq!(mv(&mut o, TabMove::Close, &dir), Moved::Entered);
    assert_eq!(read(&dir, CLOSED).as_deref(), Some("A"), "the slot is untouched");
    assert!(!dir.join("notes-3.txt").exists());
    assert_eq!(numbers(&o), vec![1, 2]);
    // A file changed behind an unedited empty pad is not lost: it is set aside.
    let t = TempPath::dir("sw-close-behind");
    let dir = state(&t, &[(FIRST, "a"), ("notes-2.txt", "b"), ("notes-3.txt", "")]);
    let mut o = open(&dir);
    mv(&mut o, TabMove::Jump(3), &dir);
    std::fs::write(dir.join("notes-3.txt"), "late").unwrap();
    mv(&mut o, TabMove::Close, &dir);
    assert_eq!(read(&dir, CLOSED).as_deref(), Some("late"));
}

#[test]
fn a_tab_whose_file_vanished_is_kept_from_its_text() {
    let t = TempPath::dir("sw-close-vanished");
    let dir = state(&t, &[(FIRST, "a"), ("notes-2.txt", "b")]);
    let mut o = open(&dir);
    std::fs::remove_file(dir.join(FIRST)).unwrap();
    assert_eq!(mv(&mut o, TabMove::Close, &dir), Moved::Entered);
    assert_eq!(read(&dir, CLOSED).as_deref(), Some("a"), "the text went to the slot");
    assert_eq!(mv(&mut o, TabMove::Reopen, &dir), Moved::Entered);
    assert_eq!(o.model.pad.text(), "a");
    // A refused slot still stops that close.
    let t = TempPath::dir("sw-close-vanished-refused");
    let dir = state(&t, &[(FIRST, "a"), ("notes-2.txt", "b")]);
    let target = t.join("outside.txt");
    std::fs::write(&target, "qa").unwrap();
    std::os::unix::fs::symlink(&target, dir.join(CLOSED)).unwrap();
    let mut o = open(&dir);
    std::fs::remove_file(dir.join(FIRST)).unwrap();
    assert_eq!(mv(&mut o, TabMove::Close, &dir), Moved::Stayed);
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "qa");
}

#[test]
fn closing_a_new_tab_with_no_file_keeps_nothing_and_closes() {
    let t = TempPath::dir("sw-close-new");
    let dir = state(&t, &[(FIRST, "a"), ("notes-2.txt", "b")]);
    let mut o = open(&dir);
    assert_eq!(mv(&mut o, TabMove::New, &dir), Moved::Entered);
    assert_eq!(numbers(&o), vec![1, 2, 3]);
    assert_eq!(mv(&mut o, TabMove::Close, &dir), Moved::Entered);
    assert_eq!(numbers(&o), vec![1, 2]);
    assert!(!dir.join(CLOSED).exists(), "an empty new tab sets nothing aside");
}

#[test]
fn the_only_tab_is_emptied_not_removed() {
    let t = TempPath::dir("sw-close-only");
    let dir = state(&t, &[(FIRST, "a")]);
    let mut o = open(&dir);
    assert_eq!(mv(&mut o, TabMove::Close, &dir), Moved::Entered);
    assert_eq!(read(&dir, CLOSED).as_deref(), Some("a"));
    assert!(!dir.join(FIRST).exists());
    assert_eq!(numbers(&o), vec![1]);
    assert_eq!(o.model.pad.text(), "");
    // Empty and alone: nothing to close, nothing written.
    assert_eq!(mv(&mut o, TabMove::Close, &dir), Moved::Stayed);
    assert_eq!(read(&dir, CLOSED).as_deref(), Some("a"));
}

#[test]
fn a_refused_file_keeps_its_number() {
    let t = TempPath::dir("sw-close-ro");
    let dir = state(&t, &[(FIRST, "a"), ("notes-3.txt", "c")]);
    let target = t.join("outside.txt");
    std::fs::write(&target, "qa").unwrap();
    std::os::unix::fs::symlink(&target, dir.join("notes-2.txt")).unwrap();
    let mut o = open(&dir);
    assert_eq!(mv(&mut o, TabMove::Close, &dir), Moved::Entered);
    assert!(std::fs::symlink_metadata(dir.join("notes-2.txt")).unwrap().file_type().is_symlink());
    assert_eq!(read(&dir, "notes-3.txt").as_deref(), Some("c"));
    assert!(!dir.join(FIRST).exists());
    // Tab 1 is still in the list, empty, and shows: the file of tab 1 is free.
    assert_eq!(numbers(&o), vec![1, 2, 3]);
    assert_eq!(o.tabs.current_number(), 1);
    assert_eq!(o.model.pad.text(), "");
}

#[test]
fn a_failed_rename_leaves_holes_and_loses_nothing() {
    let t = TempPath::dir("sw-close-hole");
    let dir = state(&t, &[(FIRST, "a"), ("notes-2.txt", "b"), ("notes-3.txt", "c")]);
    let mut o = open(&dir);
    let target = t.join("outside.txt");
    std::fs::write(&target, "qa").unwrap();
    std::fs::remove_file(dir.join("notes-3.txt")).unwrap();
    std::os::unix::fs::symlink(&target, dir.join("notes-3.txt")).unwrap();
    mv(&mut o, TabMove::Jump(2), &dir);
    assert_eq!(mv(&mut o, TabMove::Close, &dir), Moved::Entered);
    assert_eq!(read(&dir, CLOSED).as_deref(), Some("b"));
    assert!(std::fs::symlink_metadata(dir.join("notes-3.txt")).unwrap().file_type().is_symlink());
    assert_eq!(read(&dir, FIRST).as_deref(), Some("a"));
    assert_eq!(numbers(&o), vec![1, 3]);
}

#[test]
fn a_refused_slot_stops_the_close() {
    let t = TempPath::dir("sw-close-refused-slot");
    let dir = state(&t, &[(FIRST, "a"), ("notes-2.txt", "b")]);
    let target = t.join("outside.txt");
    std::fs::write(&target, "qa").unwrap();
    std::os::unix::fs::symlink(&target, dir.join(CLOSED)).unwrap();
    let mut o = open(&dir);
    assert_eq!(mv(&mut o, TabMove::Close, &dir), Moved::Stayed);
    assert_eq!(o.model.message(), Some(NOT_KEPT));
    assert_eq!(read(&dir, FIRST).as_deref(), Some("a"));
    assert_eq!(numbers(&o), vec![1, 2]);
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "qa");
    assert!(std::fs::symlink_metadata(dir.join(CLOSED)).unwrap().file_type().is_symlink());
}

#[test]
fn renumber_skips_a_tab_without_a_file() {
    let t = TempPath::dir("sw-close-nofile");
    let dir = state(&t, &[(FIRST, "a"), ("notes-2.txt", "b")]);
    let mut o = open(&dir);
    mv(&mut o, TabMove::New, &dir);
    assert_eq!(o.tabs.current_number(), 3);
    mv(&mut o, TabMove::Jump(1), &dir);
    assert_eq!(mv(&mut o, TabMove::Close, &dir), Moved::Entered);
    assert_eq!(numbers(&o), vec![1, 2]);
    assert_eq!(read(&dir, FIRST).as_deref(), Some("b"));
    assert!(!dir.join("notes-2.txt").exists());
    assert!(!dir.join("notes-3.txt").exists());
}

#[test]
fn a_switch_to_a_refused_tab_shows_its_read_only_look() {
    let t = TempPath::dir("sw-look");
    let dir = state(&t, &[(FIRST, "a")]);
    let target = t.join("outside.txt");
    std::fs::write(&target, "qa").unwrap();
    std::os::unix::fs::symlink(&target, dir.join("notes-2.txt")).unwrap();
    let mut o = open(&dir);
    mv(&mut o, TabMove::Next, &dir);
    let tab = o.tabs.list().get(o.tabs.current()).unwrap();
    assert!(tab.read_only);
    assert_eq!(tab.name, READ_ONLY_NAME);
}

#[test]
fn pins_persist_and_remap_on_close_and_sidebar_hydrates() {
    let t = TempPath::dir("sw-pins-sidebar");
    let dir =
        state(&t, &[(FIRST, "# One\nFirst note"), ("notes-2.txt", "# Two\n[ ] Buy coffee #home"), ("notes-3.txt", "# Three\n#dev/rust")]);
    let mut o = open(&dir);
    mv(&mut o, TabMove::Jump(3), &dir);
    assert_eq!(mv(&mut o, TabMove::Pin, &dir), Moved::Stayed);
    assert!(o.tabs.current_pinned());
    assert_eq!(o.tabs.pinned_numbers(), vec![3]);

    // Reopening restores pinned state on tab 3.
    let mut reopened = open(&dir);
    assert_eq!(reopened.tabs.pinned_numbers(), vec![3]);

    // Closing tab 2 renumbers tab 3 -> 2 and keeps it pinned on disk.
    mv(&mut reopened, TabMove::Jump(2), &dir);
    assert_eq!(mv(&mut reopened, TabMove::Close, &dir), Moved::Entered);
    assert_eq!(reopened.tabs.pinned_numbers(), vec![2]);
    let after = open(&dir);
    assert_eq!(after.tabs.pinned_numbers(), vec![2]);

    // Hydrating sidebar populates tags/search bodies and TabMove::Select preserves sidebar.open.
    let mut o = after;
    o.model.sidebar.open = true;
    crate::disk::switch::hydrate_sidebar(&dir, &mut o.tabs, o.model.pad.text());
    assert!(o.tabs.list().iter().any(|tab| tab.tags.iter().any(|tag| tag == "dev/rust")));
    assert_eq!(mv(&mut o, TabMove::Select(1), &dir), Moved::Entered);
    assert!(o.model.sidebar.open, "sidebar stays open across sidebar selection");
}

#[test]
fn follow_link_jumps_to_existing_or_creates_new_note() {
    let t = TempPath::dir("sw-wikilink");
    let dir = state(&t, &[(FIRST, "# Home\nSee [[Ideas]] or [[Fresh Topic]]"), ("notes-2.txt", "# Ideas\nHello")]);
    let mut o = open(&dir);
    assert_eq!(crate::disk::switch::follow_link(&mut o.model, &mut o.seen, &mut o.tabs, "ideas", &dir), Moved::Entered);
    assert_eq!(o.tabs.current_number(), 2);
    assert_eq!(o.model.pad.text(), "# Ideas\nHello");

    assert_eq!(crate::disk::switch::follow_link(&mut o.model, &mut o.seen, &mut o.tabs, "Fresh Topic", &dir), Moved::Entered);
    assert_eq!(o.tabs.current_number(), 3);
    assert_eq!(o.model.pad.text(), "# Fresh Topic\n\n");
    assert!(o.model.dirty);
}
