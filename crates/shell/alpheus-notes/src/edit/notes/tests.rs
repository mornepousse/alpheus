//! The pad model's tests: keys, scroll, messages.
use super::*;
use crate::edit::keys::NoteKey;
use crate::edit::motion::Motion;
use crate::tabs::messages::{CONFIRM_CLOSE, READ_ONLY_CLOSE};
use crate::text::lines::{lines, locate};
use alpheus_common::exec::executor::MAX_INPUT;

fn mv(to: Motion) -> NoteKey {
    NoteKey::Move { to, extend: false }
}

fn type_str(n: &mut Notes, s: &str) {
    for c in s.chars() {
        n.key(NoteKey::Char(c));
    }
}

fn row_col(n: &Notes) -> (usize, u16) {
    let ls = lines(n.pad.text(), n.width);
    locate(n.pad.text(), &ls, n.pad.caret())
}

fn numbered(count: usize) -> String {
    (0..count).map(|i| format!("l{i}")).collect::<Vec<_>>().join("\n")
}

#[test]
fn typing_marks_dirty_and_enter_breaks_the_line() {
    let mut n = Notes::new(String::new(), None);
    assert_eq!(n.status(), "saved");
    type_str(&mut n, "buy");
    assert_eq!(n.key(NoteKey::Enter), NotesOutcome::Redraw);
    type_str(&mut n, "milk");
    assert_eq!(n.pad.text(), "buy\nmilk");
    assert!(n.dirty);
    assert_eq!(n.status(), "edited");
    n.key(NoteKey::Tab);
    assert_eq!(n.pad.text(), "buy\nmilk    ");
}

#[test]
fn escape_closes_and_never_edits() {
    let mut n = Notes::new("x".into(), None);
    assert_eq!(n.key(NoteKey::Escape), NotesOutcome::Close);
    assert_eq!(n.pad.text(), "x");
    assert!(!n.dirty);
}

#[test]
fn up_and_down_keep_a_goal_column() {
    let mut n = Notes::new("abcdef\nab\nabcdef".into(), None);
    n.set_area(20, 5);
    n.pad.set_caret(5, false);
    assert_eq!(n.key(mv(Motion::Down)), NotesOutcome::Redraw);
    assert_eq!(row_col(&n), (1, 2));
    n.key(mv(Motion::Down));
    assert_eq!(row_col(&n), (2, 5));
    n.key(mv(Motion::Up));
    n.key(mv(Motion::Left));
    assert_eq!(row_col(&n), (1, 1), "any other key resets the goal");
    n.key(mv(Motion::Down));
    assert_eq!(row_col(&n), (2, 1));
}

#[test]
fn page_down_moves_one_screen_and_scrolls() {
    let mut n = Notes::new(numbered(40), None);
    n.set_area(20, 14);
    n.pad.set_caret(0, false);
    n.key(mv(Motion::DocStart));
    n.key(mv(Motion::PageDown));
    let (row, _) = row_col(&n);
    assert_eq!(row, 13);
    assert!(n.top() <= row && row < n.top() + 14);
    n.key(mv(Motion::DocEnd));
    let (row, _) = row_col(&n);
    assert_eq!(row, 39);
    assert!(n.top() <= row && row < n.top() + 14, "the last row is visible");
    n.key(mv(Motion::PageUp));
    assert_eq!(row_col(&n).0, 26);
}

#[test]
fn copy_and_cut_need_a_selection_and_respect_the_input_cap() {
    let mut n = Notes::new("token 1234".into(), None);
    n.pad.set_caret(0, false);
    assert_eq!(n.key(NoteKey::Copy), NotesOutcome::Nothing);
    assert_eq!(n.key(NoteKey::Cut), NotesOutcome::Nothing);
    n.key(NoteKey::SelectAll);
    assert_eq!(n.key(NoteKey::Copy), NotesOutcome::Copy { text: "token 1234".into(), cut: false });
    assert_eq!(n.key(NoteKey::Cut), NotesOutcome::Copy { text: "token 1234".into(), cut: true });
    assert_eq!(n.pad.text(), "token 1234", "nothing is cut before the copy started");
    assert_eq!(n.after_copy(true, Ok(())), NotesOutcome::Redraw);
    assert_eq!(n.pad.text(), "");
    assert!(n.dirty);

    let mut n = Notes::new("token".into(), None);
    n.key(NoteKey::SelectAll);
    assert_eq!(n.key(NoteKey::Cut), NotesOutcome::Copy { text: "token".into(), cut: true });
    assert_eq!(n.after_copy(true, Err("wl-copy: program not found".into())), NotesOutcome::Redraw);
    assert_eq!(n.pad.text(), "token");
    assert_eq!(n.message(), Some("wl-copy: program not found"));

    let mut big = Notes::new("a".repeat(MAX_INPUT + 1), None);
    big.key(NoteKey::SelectAll);
    assert_eq!(big.key(NoteKey::Copy), NotesOutcome::Redraw);
    assert_eq!(big.message(), Some("selection too large to copy (4 KiB at most)"));
    let mut ok = Notes::new("a".repeat(MAX_INPUT), None);
    ok.key(NoteKey::SelectAll);
    assert!(matches!(ok.key(NoteKey::Copy), NotesOutcome::Copy { .. }), "exactly the cap is fine");
}

#[test]
fn a_read_only_pad_moves_and_copies_but_never_edits() {
    let mut n = Notes::new("x".into(), Some(Refusal::TooLarge));
    for k in [NoteKey::Char('y'), NoteKey::Backspace, NoteKey::Enter, NoteKey::Tab, NoteKey::Delete, NoteKey::WordBackspace, NoteKey::Paste]
    {
        assert_eq!(n.key(k), NotesOutcome::Redraw, "{k:?}");
        assert_eq!(n.pad.text(), "x", "{k:?}");
        assert!(!n.dirty, "{k:?}");
        assert_eq!(n.message(), Some("read only: notes.txt is too large"), "{k:?}");
    }
    assert_eq!(n.paste("z"), NotesOutcome::Redraw);
    assert_eq!(n.pad.text(), "x");
    assert_eq!(n.key(mv(Motion::Left)), NotesOutcome::Redraw);
    assert_eq!(n.message(), None, "any key clears the message");
    n.key(NoteKey::SelectAll);
    assert_eq!(n.key(NoteKey::Copy), NotesOutcome::Copy { text: "x".into(), cut: false });
    assert_eq!(n.key(NoteKey::Cut), NotesOutcome::Copy { text: "x".into(), cut: false });
    assert_eq!(n.after_copy(false, Ok(())), NotesOutcome::Nothing);
    assert_eq!(n.pad.text(), "x");
    assert_eq!(n.status(), "read only");
}

#[test]
fn paste_inserts_cleaned_text_and_says_when_full() {
    let mut n = Notes::new(String::new(), None);
    assert_eq!(n.paste("a\r\nb"), NotesOutcome::Redraw);
    assert_eq!(n.pad.text(), "a\nb");
    assert!(n.dirty);
    let mut full = Notes::new("a".repeat(crate::text::pad::CAP - 1), None);
    assert_eq!(full.paste("bcd"), NotesOutcome::Redraw);
    assert_eq!(full.pad.text().len(), crate::text::pad::CAP);
    assert_eq!(full.message(), Some("the pad is full (64 KiB)"));
    assert_eq!(full.key(NoteKey::Char('x')), NotesOutcome::Redraw, "a full pad still says so");
    assert_eq!(full.message(), Some("the pad is full (64 KiB)"));
    assert_eq!(full.key(NoteKey::Delete), NotesOutcome::Redraw, "the message goes with the next key");
    assert_eq!(full.message(), None);
}

#[test]
fn click_places_the_caret_and_scroll_never_moves_it() {
    let mut n = Notes::new(numbered(40), None);
    n.set_area(20, 14);
    n.key(mv(Motion::DocStart));
    assert_eq!(n.scroll(5), NotesOutcome::Redraw);
    assert_eq!(n.top(), 5);
    assert_eq!(n.pad.caret(), 0, "the wheel leaves the caret");
    assert_eq!(n.scroll(-100), NotesOutcome::Redraw);
    assert_eq!(n.top(), 0);
    assert_eq!(n.scroll(-1), NotesOutcome::Nothing);
    n.scroll(1000);
    assert_eq!(n.top(), 40 - 14, "never past the last screen");
    assert_eq!(n.click(2, 1), NotesOutcome::Redraw);
    assert_eq!(row_col(&n), (26 + 2, 1));
    assert_eq!(n.pad.text().get(n.pad.caret()..n.pad.caret() + 3), Some("28\n"), "column 1 of l28 is the 2");
    assert!(!n.dirty);
}

#[test]
fn the_status_word_order() {
    let mut n = Notes::new("x".into(), None);
    assert_eq!(n.status(), "saved");
    n.dirty = true;
    assert_eq!(n.status(), "edited");
    n.save_failed = true;
    assert_eq!(n.status(), "not saved");
    n.read_only = Some(Refusal::NotUtf8);
    assert_eq!(n.status(), "read only");
}

#[test]
fn refusal_words() {
    assert_eq!(Refusal::TooLarge.word(), "is too large");
    assert_eq!(Refusal::NotUtf8.word(), "is not UTF-8");
    assert_eq!(Refusal::NotOurs.word(), "is not ours");
    assert_eq!(Refusal::Unreadable.word(), "could not be read");
    assert_eq!(Refusal::NotClean.word(), "has tabs or control characters");
}

/// A refused pad says why on the help row from its open, before any key.
#[test]
fn a_read_only_pad_says_why_at_open() {
    let n = Notes::new("x".into(), Some(Refusal::NotClean));
    assert_eq!(n.message(), Some("read only: notes.txt has tabs or control characters"));
    assert_eq!(Notes::new("x".into(), None).message(), None);
}

#[test]
fn a_new_pad_is_scrolled_to_its_caret() {
    let mut n = Notes::new(numbered(40), None);
    n.set_area(20, 14);
    assert_eq!(n.top(), 40 - 14);
}

#[test]
fn shift_moves_select_and_typing_replaces() {
    let mut n = Notes::new("hello world".into(), None);
    n.key(mv(Motion::DocStart));
    n.key(NoteKey::Move { to: Motion::WordRight, extend: true });
    assert_eq!(n.pad.selected(), Some("hello"));
    n.key(NoteKey::Char('J'));
    assert_eq!(n.pad.text(), "J world");
}

#[test]
fn a_big_delete_never_leaves_blank_rows() {
    let mut n = Notes::new(numbered(40), None);
    n.set_area(20, 14);
    assert_eq!(n.top(), 26);
    n.key(NoteKey::Move { to: Motion::DocStart, extend: true });
    n.key(NoteKey::Backspace);
    assert_eq!(n.pad.text(), "");
    assert_eq!(n.top(), 0);
    let mut n = Notes::new(numbered(40), None);
    n.set_area(20, 14);
    for _ in 0..10 {
        n.key(NoteKey::Move { to: Motion::Up, extend: true });
    }
    n.key(NoteKey::Backspace);
    let rows = lines(n.pad.text(), n.width).len();
    assert_eq!(rows, 30);
    assert_eq!(n.top(), rows - 14, "the last screen is full");
}

fn at_caret(text: &str, caret: usize) -> Notes {
    let mut n = Notes::new(text.to_string(), None);
    n.pad.set_caret(caret, false);
    n
}

#[test]
fn ctrl_enter_ticks_and_unticks() {
    let mut n = at_caret("[ ] milk", 8);
    n.key(NoteKey::Tick);
    assert_eq!((n.pad.text(), n.pad.caret(), n.dirty), ("[x] milk", 8, true));
    n.key(NoteKey::Tick);
    assert_eq!(n.pad.text(), "[ ] milk");
    let mut n = at_caret("[X] a", 5);
    n.key(NoteKey::Tick);
    assert_eq!(n.pad.text(), "[ ] a");
}

#[test]
fn ctrl_enter_adds_a_box_after_the_indent() {
    let mut n = at_caret("  ! call", 8);
    n.key(NoteKey::Tick);
    assert_eq!((n.pad.text(), n.pad.caret()), ("  [ ] ! call", 12));
    let mut n = at_caret("", 0);
    n.key(NoteKey::Tick);
    assert_eq!((n.pad.text(), n.pad.caret()), ("[ ] ", 4));
    let mut n = at_caret("a\nb", 3);
    n.key(NoteKey::Tick);
    assert_eq!(n.pad.text(), "a\n[ ] b");
}

#[test]
fn ctrl_enter_keeps_the_selection() {
    let mut n = at_caret("ab", 0);
    n.pad.set_caret(2, true);
    n.key(NoteKey::Tick);
    assert_eq!(n.pad.text(), "[ ] ab");
    assert_eq!(n.pad.selection(), Some(4..6));
}

#[test]
fn a_read_only_pad_refuses_the_tick() {
    let mut n = Notes::new("[ ] a".to_string(), Some(Refusal::NotClean));
    n.key(NoteKey::Tick);
    assert_eq!(n.pad.text(), "[ ] a");
    assert_eq!(n.message(), Some("read only: notes.txt has tabs or control characters"));
}

#[test]
fn a_full_pad_refuses_a_new_box_whole() {
    let mut n = Notes::new("a".repeat(crate::text::pad::CAP - 2), None);
    n.key(NoteKey::Tick);
    assert_eq!(n.pad.text().len(), crate::text::pad::CAP - 2);
    assert_eq!(n.message(), Some("the pad is full (64 KiB)"));
}

#[test]
fn a_click_on_the_box_ticks_without_moving_the_caret() {
    let mut n = at_caret("buy\n  [ ] milk", 0);
    n.click(1, 3);
    assert_eq!((n.pad.text(), n.pad.caret()), ("buy\n  [x] milk", 0));
    assert!(n.dirty);
    let mut n = at_caret("buy\n  [ ] milk", 0);
    n.click(1, 5);
    assert_eq!(n.pad.text(), "buy\n  [ ] milk");
    assert_ne!(n.pad.caret(), 0);
    n.click(1, 1);
    assert_eq!(n.pad.text(), "buy\n  [ ] milk");
}

#[test]
fn a_click_on_a_wrapped_row_never_ticks() {
    let mut n = Notes::new(format!("[ ] {}", "a".repeat(20)), None);
    n.set_area(10, 14);
    n.click(1, 1);
    assert_eq!(n.pad.text(), format!("[ ] {}", "a".repeat(20)));
}

#[test]
fn a_read_only_click_on_a_box_refuses() {
    let mut n = Notes::new("[ ] a".to_string(), Some(Refusal::NotClean));
    n.pad.set_caret(5, false);
    n.click(0, 1);
    assert_eq!((n.pad.text(), n.pad.caret()), ("[ ] a", 5));
    assert_eq!(n.message(), Some("read only: notes.txt has tabs or control characters"));
}

#[test]
fn brackets_then_space_make_a_box() {
    let mut n = Notes::new(String::new(), None);
    type_str(&mut n, "[] ");
    assert_eq!((n.pad.text(), n.pad.caret(), n.dirty), ("[ ] ", 4, true));
    let mut n = Notes::new("  ".to_string(), None);
    type_str(&mut n, "[] ");
    assert_eq!(n.pad.text(), "  [ ] ");
}

#[test]
fn brackets_inside_a_line_stay_brackets() {
    let mut n = Notes::new("buy ".to_string(), None);
    type_str(&mut n, "[] ");
    assert_eq!(n.pad.text(), "buy [] ");
}

#[test]
fn a_pasted_box_is_not_converted() {
    let mut n = Notes::new(String::new(), None);
    n.paste("[] ");
    assert_eq!(n.pad.text(), "[] ");
}

#[test]
fn enter_continues_the_list_with_its_indent() {
    let mut n = Notes::new("  [x] milk".to_string(), None);
    n.key(NoteKey::Enter);
    assert_eq!((n.pad.text(), n.pad.caret()), ("  [x] milk\n  [ ] ", 17));
}

#[test]
fn enter_in_the_middle_of_a_boxed_line_splits_it() {
    let mut n = at_caret("[ ] ab", 5);
    n.key(NoteKey::Enter);
    assert_eq!((n.pad.text(), n.pad.caret()), ("[ ] a\n[ ] b", 10));
}

#[test]
fn enter_on_an_empty_box_ends_the_list() {
    let mut n = Notes::new("[ ] a\n  [ ] ".to_string(), None);
    n.key(NoteKey::Enter);
    assert_eq!((n.pad.text(), n.pad.caret()), ("[ ] a\n  ", 8));
}

#[test]
fn enter_before_the_box_or_with_a_selection_is_a_newline() {
    let mut n = at_caret("[ ] a", 2);
    n.key(NoteKey::Enter);
    assert_eq!(n.pad.text(), "[ \n] a");
    let mut n = at_caret("[ ] a", 4);
    n.pad.set_caret(5, true);
    n.key(NoteKey::Enter);
    assert_eq!(n.pad.text(), "[ ] \n");
}

#[test]
fn a_full_pad_refuses_a_continued_box_whole() {
    let text = format!("[ ] {}", "a".repeat(crate::text::pad::CAP - 6));
    let mut n = Notes::new(text.clone(), None);
    n.key(NoteKey::Enter);
    assert_eq!(n.pad.text(), text);
    assert_eq!(n.message(), Some("the pad is full (64 KiB)"));
}

#[test]
fn a_read_only_pad_refuses_enter_and_space() {
    let mut n = Notes::new("[ ] a".to_string(), Some(Refusal::NotClean));
    n.key(NoteKey::Enter);
    n.key(NoteKey::Char(' '));
    assert_eq!(n.pad.text(), "[ ] a");
}

#[test]
fn a_click_tick_keeps_the_scroll() {
    let text = (0..10).map(|i| if i == 6 { "[ ] six".to_string() } else { format!("l{i}") }).collect::<Vec<_>>().join("\n");
    let mut n = at_caret(&text, 0);
    n.set_area(10, 3);
    n.scroll(5);
    assert_eq!(n.top(), 5);
    n.click(1, 1);
    assert!(n.pad.text().contains("[x] six"));
    assert_eq!((n.pad.caret(), n.top()), (0, 5));
}

#[test]
fn a_full_pad_refuses_a_box_made_at_the_cap_whole() {
    let cap = crate::text::pad::CAP;
    let mut n = Notes::new("a".repeat(cap - 3) + "\n", None);
    type_str(&mut n, "[]");
    assert_eq!(n.pad.text().len(), cap);
    n.key(NoteKey::Char(' '));
    assert!(n.pad.text().ends_with("\n[]"));
    assert_eq!(n.message(), Some("the pad is full (64 KiB)"));
}

/// A refused tab names its own file, not `notes.txt`.
#[test]
fn a_refused_tab_names_its_file() {
    let n = Notes::new_for(String::new(), Some(Refusal::NotOurs), "notes-3.txt");
    assert_eq!(n.message(), Some("read only: notes-3.txt is not ours"));
    let mut n = Notes::new_for("x".into(), Some(Refusal::NotOurs), "notes-3.txt");
    n.key(mv(Motion::Left));
    assert_eq!(n.key(NoteKey::Char('y')), NotesOutcome::Redraw);
    assert_eq!(n.message(), Some("read only: notes-3.txt is not ours"), "a refused edit says it again");
}

fn closable(text: &str) -> Notes {
    Notes::new(text.to_string(), None)
}

#[test]
fn ctrl_w_asks_then_closes() {
    let mut n = closable("lait");
    assert_eq!(n.key(NoteKey::CloseTab), NotesOutcome::Redraw);
    assert_eq!(n.message(), Some(CONFIRM_CLOSE));
    assert_eq!(n.key(NoteKey::CloseTab), NotesOutcome::Tabs(TabMove::Close));
}

#[test]
fn an_empty_tab_closes_without_asking() {
    let mut n = closable("");
    assert_eq!(n.key(NoteKey::CloseTab), NotesOutcome::Tabs(TabMove::Close));
}

#[test]
fn esc_cancels_the_question_and_keeps_the_pad() {
    let mut n = closable("lait");
    n.key(NoteKey::CloseTab);
    assert_eq!(n.key(NoteKey::Escape), NotesOutcome::Redraw);
    assert_eq!(n.message(), None);
    assert_eq!(n.key(NoteKey::Escape), NotesOutcome::Close);
}

#[test]
fn another_key_cancels_and_acts() {
    let mut n = closable("lait");
    n.key(NoteKey::CloseTab);
    n.key(NoteKey::Char('x'));
    assert_eq!(n.pad.text(), "laitx");
    assert_eq!(n.key(NoteKey::CloseTab), NotesOutcome::Redraw, "asks again");
    assert_eq!(n.message(), Some(CONFIRM_CLOSE));
}

#[test]
fn a_click_cancels_the_question() {
    let mut n = closable("lait");
    n.key(NoteKey::CloseTab);
    n.click(0, 0);
    assert_eq!(n.key(NoteKey::CloseTab), NotesOutcome::Redraw);
    assert_eq!(n.message(), Some(CONFIRM_CLOSE));
}

#[test]
fn a_read_only_tab_cannot_be_closed() {
    let mut n = Notes::new_for("lait".to_string(), Some(Refusal::NotOurs), "notes.txt");
    for _ in 0..2 {
        assert_eq!(n.key(NoteKey::CloseTab), NotesOutcome::Redraw);
        assert_eq!(n.message(), Some(READ_ONLY_CLOSE));
    }
}

#[test]
fn tab_moves_pass_even_read_only() {
    let mut n = Notes::new_for("lait".to_string(), Some(Refusal::NotOurs), "notes.txt");
    assert_eq!(n.key(NoteKey::NewTab), NotesOutcome::Tabs(TabMove::New));
    assert_eq!(n.key(NoteKey::NextTab), NotesOutcome::Tabs(TabMove::Next));
    assert_eq!(n.key(NoteKey::PrevTab), NotesOutcome::Tabs(TabMove::Prev));
    assert_eq!(n.key(NoteKey::Jump(3)), NotesOutcome::Tabs(TabMove::Jump(3)));
    assert_eq!(n.key(NoteKey::ReopenTab), NotesOutcome::Tabs(TabMove::Reopen));
}

#[test]
fn cancel_confirm_says_whether_a_question_was_dropped() {
    let mut n = Notes::new("todo".to_string(), None);
    assert!(!n.cancel_confirm());
    n.key(NoteKey::CloseTab);
    assert_eq!(n.message(), Some(CONFIRM_CLOSE));
    assert!(n.cancel_confirm());
    assert_eq!(n.message(), None);
}

#[test]
fn ctrl_f_finds_case_insensitively_wraps_and_works_read_only() {
    let mut n = Notes::new("Alpha beta\nALPHA gamma\nalpha".to_string(), Some(Refusal::NotOurs));
    n.pad.set_caret(0, false);
    assert_eq!(n.key(NoteKey::Find), NotesOutcome::Redraw);
    assert!(n.find().is_some());
    for c in "alpha".chars() {
        assert_eq!(n.key(NoteKey::Char(c)), NotesOutcome::Redraw);
    }
    let f = n.find().unwrap();
    assert_eq!(f.matches.len(), 3);
    assert_eq!(f.current, Some(0));
    assert_eq!(n.pad.selected(), Some("Alpha"));

    // Enter / FindNext steps forward and wraps; Up / FindPrev steps back.
    assert_eq!(n.key(NoteKey::Enter), NotesOutcome::Redraw);
    assert_eq!(n.pad.selected(), Some("ALPHA"));
    assert_eq!(n.key(NoteKey::FindNext), NotesOutcome::Redraw);
    assert_eq!(n.pad.selected(), Some("alpha"));
    assert_eq!(n.key(NoteKey::FindNext), NotesOutcome::Redraw);
    assert_eq!(n.pad.selected(), Some("Alpha"), "wraps to first");
    assert_eq!(n.key(NoteKey::FindPrev), NotesOutcome::Redraw);
    assert_eq!(n.pad.selected(), Some("alpha"), "wraps to last");

    // Copy works while searching; Escape closes search without closing the pad and keeps selection.
    assert_eq!(n.key(NoteKey::Copy), NotesOutcome::Copy { text: "alpha".into(), cut: false });
    assert_eq!(n.key(NoteKey::Escape), NotesOutcome::Redraw);
    assert!(n.find().is_none());
    assert_eq!(n.pad.selected(), Some("alpha"));

    // F3 outside the search bar steps to the next occurrence of the current selection.
    assert_eq!(n.key(NoteKey::FindNext), NotesOutcome::Redraw);
    assert_eq!(n.pad.selected(), Some("Alpha"));

    // Second Escape closes the pad.
    assert_eq!(n.key(NoteKey::Escape), NotesOutcome::Close);
}

#[test]
fn ctrl_f_prefills_from_single_line_selection_and_handles_unicode_case_folding() {
    let mut n = Notes::new("Café İstanbul café".to_string(), None);
    n.pad.select_range(0, "Café".len());
    assert_eq!(n.key(NoteKey::Find), NotesOutcome::Redraw);
    assert_eq!(n.find().unwrap().query, "Café");
    assert_eq!(n.find().unwrap().matches.len(), 2);

    // Clear query and search for a word after Turkish capital I-with-dot (whose lowercase expands in UTF-8).
    assert_eq!(n.key(NoteKey::WordBackspace), NotesOutcome::Redraw);
    assert_eq!(n.find().unwrap().query, "");
    for c in "café".chars() {
        n.key(NoteKey::Char(c));
    }
    assert_eq!(n.find().unwrap().matches.len(), 2);
    assert_eq!(n.pad.text().get(n.find().unwrap().matches[1].clone()), Some("café"));
}

#[test]
fn notes_append_updates_open_pad_and_refuses_read_only() {
    let mut n = Notes::new("first".to_string(), None);
    assert_eq!(n.key(NoteKey::Find), NotesOutcome::Redraw);
    assert!(n.find().is_some());
    n.append("second\n").expect("append");
    assert_eq!(n.pad.text(), "first\nsecond");
    assert!(n.dirty);
    assert!(n.find().is_none(), "active find bar cleared on external append");
    assert_eq!(n.pad.caret(), n.pad.text().len());

    let mut ro = Notes::new("locked".to_string(), Some(Refusal::NotOurs));
    let err = ro.append("more").unwrap_err();
    assert!(matches!(err, crate::disk::append::AppendError::ReadOnly(_)), "{err:?}");
    assert_eq!(ro.pad.text(), "locked");
}

#[test]
fn undo_and_redo_coalesce_typing_and_revert_edits() {
    let mut n = Notes::new(String::new(), None);
    for c in "hello".chars() {
        n.key(NoteKey::Char(c));
    }
    n.key(NoteKey::Char(' '));
    for c in "world".chars() {
        n.key(NoteKey::Char(c));
    }
    assert_eq!(n.pad.text(), "hello world");

    // Undo reverts "world", then " ", then "hello".
    assert_eq!(n.key(NoteKey::Undo), NotesOutcome::Redraw);
    assert_eq!(n.pad.text(), "hello ");
    assert_eq!(n.key(NoteKey::Undo), NotesOutcome::Redraw);
    assert_eq!(n.pad.text(), "hello");
    assert_eq!(n.key(NoteKey::Undo), NotesOutcome::Redraw);
    assert_eq!(n.pad.text(), "");
    assert_eq!(n.key(NoteKey::Undo), NotesOutcome::Nothing);

    // Redo steps back forward.
    assert_eq!(n.key(NoteKey::Redo), NotesOutcome::Redraw);
    assert_eq!(n.pad.text(), "hello");
    assert_eq!(n.key(NoteKey::Redo), NotesOutcome::Redraw);
    assert_eq!(n.pad.text(), "hello ");
    // A new edit drops remaining redo.
    n.key(NoteKey::Char('!'));
    assert_eq!(n.key(NoteKey::Redo), NotesOutcome::Nothing);
    assert_eq!(n.pad.text(), "hello !");

    // Tick and line move are each undoable.
    n.key(NoteKey::Tick);
    assert_eq!(n.pad.text(), "[ ] hello !");
    n.key(NoteKey::Undo);
    assert_eq!(n.pad.text(), "hello !");
}

#[test]
fn indent_unindent_move_lines_and_delete_line() {
    let mut n = Notes::new("one\ntwo\nthree".to_string(), None);
    // Select across "ne\nt" (bytes 1..5) and Tab → indents both lines, preserving selection.
    n.pad.select_range(1, 5);
    assert_eq!(n.key(NoteKey::Tab), NotesOutcome::Redraw);
    assert_eq!(n.pad.text(), "    one\n    two\nthree");
    assert_eq!(n.pad.selected(), Some("ne\n    t"));

    // Shift+Tab unindents both lines back.
    assert_eq!(n.key(NoteKey::Unindent), NotesOutcome::Redraw);
    assert_eq!(n.pad.text(), "one\ntwo\nthree");
    assert_eq!(n.key(NoteKey::Unindent), NotesOutcome::Nothing, "no leading spaces");

    // Move "two" up with Alt+Up.
    n.pad.set_caret(5, false);
    assert_eq!(n.key(NoteKey::MoveLineUp), NotesOutcome::Redraw);
    assert_eq!(n.pad.text(), "two\none\nthree");
    assert_eq!(n.pad.caret(), 1, "caret stays inside moved line");
    assert_eq!(n.key(NoteKey::MoveLineUp), NotesOutcome::Nothing, "already at top");

    // Move "two" back down with Alt+Down.
    assert_eq!(n.key(NoteKey::MoveLineDown), NotesOutcome::Redraw);
    assert_eq!(n.pad.text(), "one\ntwo\nthree");

    // Ctrl+Shift+K deletes the middle line and is undoable.
    assert_eq!(n.key(NoteKey::DeleteLine), NotesOutcome::Redraw);
    assert_eq!(n.pad.text(), "one\nthree");
    assert_eq!(n.key(NoteKey::Undo), NotesOutcome::Redraw);
    assert_eq!(n.pad.text(), "one\ntwo\nthree");

    // Smart Tab inside a checklist prefix indents the whole line.
    let mut list = Notes::new("[ ] buy milk".to_string(), None);
    list.pad.set_caret(4, false);
    assert_eq!(list.key(NoteKey::Tab), NotesOutcome::Redraw);
    assert_eq!(list.pad.text(), "    [ ] buy milk");
}

#[test]
fn mouse_drag_double_click_and_triple_click_select_text() {
    let mut n = Notes::new("hello world\nsecond line".to_string(), None);
    // Single click places caret and allows drag.
    let (out, drag) = n.click_at(0, 0, false);
    assert_eq!(out, NotesOutcome::Redraw);
    assert!(drag);
    assert_eq!(n.drag_to(0, 5), NotesOutcome::Redraw);
    assert_eq!(n.pad.selected(), Some("hello"));

    // Double-click selects word under cursor.
    assert_eq!(n.select_word_at(0, 8), NotesOutcome::Redraw);
    assert_eq!(n.pad.selected(), Some("world"));

    // Triple-click selects logical line.
    assert_eq!(n.select_line_at(1), NotesOutcome::Redraw);
    assert_eq!(n.pad.selected(), Some("second line"));

    // Clicking a checkbox ticks it and does not start a drag.
    let mut boxes = Notes::new("[ ] task".to_string(), None);
    let (out, drag) = boxes.click_at(0, 1, false);
    assert_eq!(out, NotesOutcome::Redraw);
    assert!(!drag);
    assert_eq!(boxes.pad.text(), "[x] task");
}

#[test]
fn bullets_and_numbered_lists_continue_and_end_on_enter() {
    let mut n = Notes::new("- milk".to_string(), None);
    n.key(NoteKey::Enter);
    assert_eq!(n.pad.text(), "- milk\n- ");
    // Enter on empty bullet removes the marker and ends the list.
    n.key(NoteKey::Enter);
    assert_eq!(n.pad.text(), "- milk\n");

    let mut num = Notes::new("  1. first".to_string(), None);
    num.key(NoteKey::Enter);
    assert_eq!(num.pad.text(), "  1. first\n  2. ");
    num.key(NoteKey::Enter);
    assert_eq!(num.pad.text(), "  1. first\n  ");
}

#[test]
fn sort_checked_and_eval_math_are_undoable() {
    let mut n = Notes::new("[x] done\n[ ] todo".to_string(), None);
    assert_eq!(n.key(NoteKey::SortChecked), NotesOutcome::Redraw);
    assert_eq!(n.pad.text(), "[ ] todo\n[x] done");
    assert_eq!(n.key(NoteKey::SortChecked), NotesOutcome::Nothing, "already sorted");
    assert_eq!(n.key(NoteKey::Undo), NotesOutcome::Redraw);
    assert_eq!(n.pad.text(), "[x] done\n[ ] todo");

    let mut calc = Notes::new("a = 100\na + 20% =".to_string(), None);
    assert_eq!(calc.key(NoteKey::EvalMath), NotesOutcome::Redraw);
    assert_eq!(calc.pad.text(), "a = 100\na + 20% = 120");
    assert_eq!(calc.key(NoteKey::Undo), NotesOutcome::Redraw);
    assert_eq!(calc.pad.text(), "a = 100\na + 20% =");
}

#[test]
fn toggle_fold_hides_section_rows_and_unfolds_on_find_or_edit() {
    let mut n = Notes::new("# Top\nline 1\nline 2\n# Next\nbody".to_string(), None);
    n.pad.set_caret(8, false); // inside "line 1" under "# Top"
    assert_eq!(n.key(NoteKey::ToggleFold), NotesOutcome::Redraw);
    // "# Top" (row 0), "# Next" (row 1), "body" (row 2): 2 hidden lines under "# Top".
    assert_eq!(n.visible_lines(55).len(), 3);
    assert_eq!(n.fold_badge_for(0), Some(2));
    assert_eq!(n.pad.caret(), 5, "caret moved to heading end");

    // Ctrl+F jumping into a folded line automatically unfolds it.
    n.key(NoteKey::Find);
    for c in "line 2".chars() {
        n.key(NoteKey::Char(c));
    }
    assert_eq!(n.visible_lines(55).len(), 5, "find unfolded the section");
    assert_eq!(n.fold_badge_for(0), None);
}

#[test]
fn palette_filters_and_runs_remove_checked_and_copy_whole() {
    let mut n = Notes::new("[ ] keep\n[x] done\n    child".to_string(), None);
    assert_eq!(n.key(NoteKey::ActionMenu), NotesOutcome::Redraw);
    assert!(n.palette.is_some());
    for c in "remove".chars() {
        assert_eq!(n.key(NoteKey::Char(c)), NotesOutcome::Redraw);
    }
    assert_eq!(n.key(NoteKey::Enter), NotesOutcome::Redraw);
    assert!(n.palette.is_none());
    assert_eq!(n.pad.text(), "[ ] keep");
    assert_eq!(n.key(NoteKey::Undo), NotesOutcome::Redraw);
    assert_eq!(n.pad.text(), "[ ] keep\n[x] done\n    child");

    assert_eq!(n.key(NoteKey::ActionMenu), NotesOutcome::Redraw);
    for c in "copy".chars() {
        n.key(NoteKey::Char(c));
    }
    assert_eq!(n.key(NoteKey::Enter), NotesOutcome::Copy { text: "[ ] keep\n[x] done\n    child".to_string(), cut: false });
}

#[test]
fn sidebar_toggle_global_search_filter_and_select() {
    let mut tabs = crate::tabs::list::Tabs::listed(&[1, 2, 3], Some(1));
    tabs.refresh(0, "groceries".to_string(), false);
    tabs.hydrate(0, "# Groceries\n[ ] Milk #home");
    tabs.refresh(1, "rust".to_string(), false);
    tabs.hydrate(1, "# Rust\nAsync tips #dev/rust");
    tabs.set_pins(&[2]);
    tabs.refresh(2, "ops".to_string(), false);
    tabs.hydrate(2, "# Ops\nDeploy #dev");

    let mut n = Notes::new("# Groceries\n[ ] Milk #home".to_string(), None);
    assert_eq!(n.key_with_tabs(NoteKey::ToggleSidebar, tabs.list(), false), NotesOutcome::Sidebar { open: true, focus_search: false });
    assert!(n.sidebar.open && !n.sidebar.focused);

    assert_eq!(n.key_with_tabs(NoteKey::GlobalSearch, tabs.list(), false), NotesOutcome::Sidebar { open: true, focus_search: true });
    assert!(n.sidebar.focused);
    for c in "#dev async".chars() {
        assert_eq!(n.key_with_tabs(NoteKey::Char(c), tabs.list(), false), NotesOutcome::Redraw);
    }
    // Only tab index 1 ("rust") matches `#dev async`.
    assert_eq!(n.key_with_tabs(NoteKey::Enter, tabs.list(), false), NotesOutcome::Tabs(TabMove::Select(1)));
    assert!(!n.sidebar.focused, "Enter returns focus to editor");

    // Esc clears query, then filter, then unfocuses.
    n.key_with_tabs(NoteKey::GlobalSearch, tabs.list(), false);
    assert!(!n.sidebar.query.is_empty());
    n.key_with_tabs(NoteKey::Escape, tabs.list(), false);
    assert!(n.sidebar.query.is_empty() && n.sidebar.focused);
    n.key_with_tabs(NoteKey::Tab, tabs.list(), false);
    assert_eq!(n.sidebar.filter, crate::edit::sidebar::SmartFilter::Pinned);
    n.key_with_tabs(NoteKey::Escape, tabs.list(), false);
    assert_eq!(n.sidebar.filter, crate::edit::sidebar::SmartFilter::All);
    n.key_with_tabs(NoteKey::Escape, tabs.list(), false);
    assert!(!n.sidebar.focused);
}

#[test]
fn ctrl_o_and_palette_follow_wiki_links() {
    let mut n = Notes::new("See [[Project Alpha]] soon".to_string(), None);
    n.pad.set_caret(0, false);
    assert_eq!(n.key(NoteKey::FollowLink), NotesOutcome::FollowLink("Project Alpha".to_string()));
    assert_eq!(n.wiki_link_at_cell(0, 6).as_deref(), Some("Project Alpha"));

    // ActionMenu also offers "Open linked note" when on a wiki-link line.
    assert_eq!(n.key(NoteKey::ActionMenu), NotesOutcome::Redraw);
    for c in "linked".chars() {
        n.key(NoteKey::Char(c));
    }
    assert_eq!(n.key(NoteKey::Enter), NotesOutcome::FollowLink("Project Alpha".to_string()));
}
