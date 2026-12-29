//! The key rules' tests: typing, the prefixes, the editing keys, the tab and the arrows.

use super::launcher::{NOW, activate, launcher, sources, typed, windows};
use crate::state::launcher::*;

#[test]
fn prefixes_switch_mode_and_backspace_returns_to_all() {
    let mut l = launcher();
    assert_eq!(l.key(Key::Char('>')), Outcome::Redraw);
    assert_eq!((l.mode, l.query.as_str()), (Mode::Commands, ""), "the prefix is consumed");
    assert_eq!(sources(&l), [Source::Command(0), Source::Command(1), Source::Command(2)]);
    typed(&mut l, ">");
    assert_eq!((l.mode, l.query.as_str()), (Mode::Commands, ">"), "no second jump: a plain character now");
    l.key(Key::Backspace);
    assert_eq!(l.key(Key::Backspace), Outcome::Redraw);
    assert_eq!((l.mode, l.query.as_str()), (Mode::All, ""), "Backspace on the empty query after a prefix: back to All");
    assert_eq!(l.key(Key::Backspace), Outcome::Nothing, "already in All");
    typed(&mut l, "w");
    assert_eq!((l.mode, l.query.as_str()), (Mode::All, "w"), "\"w\" alone filters");
    typed(&mut l, " ");
    assert_eq!((l.mode, l.query.as_str()), (Mode::Windows, ""), "\"w \" jumps to Windows");
    l.key(Key::Backspace);
    l.key(Key::Tab);
    assert_eq!(l.mode, Mode::Apps);
    typed(&mut l, ">");
    assert_eq!((l.mode, l.query.as_str()), (Mode::Apps, ">"), "prefixes only jump from All");
}

#[test]
fn configured_prefixes_are_honoured() {
    let mut config = LauncherConfig::default();
    config.prefixes.commands = "!".into();
    config.prefixes.windows = ",".into();
    let mut l = Launcher::for_apps(config, windows(), History::empty(200), NOW);
    typed(&mut l, ">");
    assert_eq!((l.mode, l.query.as_str()), (Mode::All, ">"), "the default prefix is no longer one");
    l.key(Key::CtrlU);
    typed(&mut l, "!");
    assert_eq!(l.mode, Mode::Commands);
    l.key(Key::Backspace);
    typed(&mut l, ",");
    assert_eq!(l.mode, Mode::Windows);
}

#[test]
fn ctrl_u_clears_and_ctrl_w_deletes_the_last_word() {
    let mut l = launcher();
    assert_eq!(l.key(Key::CtrlU), Outcome::Nothing, "already empty");
    assert_eq!(l.key(Key::CtrlW), Outcome::Nothing);
    typed(&mut l, "git log  ");
    assert_eq!(l.key(Key::CtrlW), Outcome::Redraw);
    assert_eq!(l.query, "git ");
    l.key(Key::CtrlW);
    assert_eq!(l.query, "");
    typed(&mut l, "abc");
    assert_eq!(l.key(Key::CtrlU), Outcome::Redraw);
    assert_eq!(l.query, "");
}

#[test]
fn moving_clamps_without_wrapping_and_keeps_the_selection_visible() {
    let mut l = launcher(); // 3 apps + 3 windows
    l.key(Key::Home); // already the top result since the catalog arrived untouched; explicit here
    l.set_list_rows(2);
    assert_eq!(l.key(Key::Up), Outcome::Nothing, "no wrap at the top");
    assert_eq!(l.key(Key::CtrlP), Outcome::Nothing);
    assert_eq!(l.key(Key::Down), Outcome::Redraw);
    assert_eq!((l.selected, l.top), (1, 0));
    l.key(Key::CtrlN);
    assert_eq!((l.selected, l.top), (2, 1), "scrolled to keep it visible");
    l.key(Key::PageDown);
    assert_eq!((l.selected, l.top), (4, 3), "a page = the visible rows");
    l.key(Key::End);
    assert_eq!((l.selected, l.top), (5, 4));
    assert_eq!(l.key(Key::Down), Outcome::Nothing, "no wrap at the bottom");
    l.key(Key::PageUp);
    assert_eq!((l.selected, l.top), (3, 3));
    l.key(Key::Home);
    assert_eq!((l.selected, l.top), (0, 0));
    l.set_list_rows(10);
    l.key(Key::End);
    assert_eq!((l.selected, l.top), (5, 0), "everything fits: never scrolled");
}

#[test]
fn tab_cycles_modes_but_not_in_script_mode() {
    let mut l = launcher();
    typed(&mut l, "f");
    assert_eq!(l.key(Key::Tab), Outcome::Redraw);
    assert_eq!((l.mode, l.query.as_str()), (Mode::Apps, "f"), "the query is kept");
    assert_eq!(sources(&l), [Source::App(1), Source::App(0), Source::App(2)]);
    l.key(Key::Tab);
    l.key(Key::Tab);
    assert_eq!(l.mode, Mode::Commands);
    l.key(Key::Tab);
    assert_eq!(l.mode, Mode::Files, "the last tab, there while recent_files is above 0");
    l.key(Key::Tab);
    assert_eq!(l.mode, Mode::All, "wraps");
    l.key(Key::BackTab);
    assert_eq!(l.mode, Mode::Files);
    let mut s = Launcher::for_script(LauncherConfig::default(), None, vec!["a".into()]);
    assert_eq!(s.key(Key::Tab), Outcome::Nothing);
    assert_eq!(s.key(Key::BackTab), Outcome::Nothing);
    assert_eq!(s.click_mode(Mode::Apps), Outcome::Nothing);
    assert!(s.is_script());
}

/// The preview panel always shows the selected result (view.rs): `Left`/`Right` do not toggle
/// it, they are ignored — recognised by `keys.rs`, but
/// a no-op here, not even clearing a message (plain `Outcome::Nothing`, nothing to redraw).
#[test]
fn left_and_right_are_ignored() {
    let mut l = launcher();
    l.key(Key::Tab); // Apps: Files, Firefox, Fish
    assert_eq!(l.key(Key::Right), Outcome::Nothing);
    assert_eq!(l.key(Key::Left), Outcome::Nothing);
    assert_eq!((l.mode, l.selected), (Mode::Apps, 0), "nothing else changed either");
}

#[test]
fn enter_activates_the_selection_escape_closes() {
    let mut l = launcher();
    // Default selection: the top result once the catalog arrives — the window
    // `for_apps` started on is not kept, since the user hasn't moved yet
    // (2026-10-05, "until the user moves, the selection stays on top").
    assert_eq!(l.key(Key::Enter), activate(Activation::App { index: 1, action: None }), "Files, the top app");
    l.key(Key::Tab);
    l.key(Key::Down);
    assert_eq!(l.key(Key::Enter), activate(Activation::App { index: 0, action: None }), "Firefox, main Exec");
    typed(&mut l, "zzz");
    assert_eq!(l.key(Key::Enter), Outcome::Nothing, "nothing selected");
    assert_eq!(l.key(Key::Escape), Outcome::Close);
}
