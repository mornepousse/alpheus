//! Choosing's tests: Enter, a click and the wheel, and the clipboard history rows.

use super::launcher::{NOW, activate, choose, launcher, sources, typed, windows};
use crate::state::launcher::*;
use alpheus_launcher_kit::clipboard::history::MAX_PINS;
use alpheus_launcher_kit::clipboard::history::clip_row::ClipRow;
use std::time::{Duration, Instant};

#[test]
fn ctrl_enter_runs_the_first_desktop_action_else_the_main_exec() {
    let mut l = launcher();
    l.key(Key::Tab);
    l.key(Key::Down); // Firefox
    assert_eq!(l.key(Key::CtrlEnter), activate(Activation::App { index: 0, action: Some(0) }));
    l.key(Key::Up); // Files
    assert_eq!(l.key(Key::CtrlEnter), activate(Activation::App { index: 1, action: None }));
    l.key(Key::BackTab); // All: apps first (default selection), then windows
    for _ in 0..3 {
        l.key(Key::Down); // past the 3 apps
    }
    assert_eq!(l.key(Key::CtrlEnter), activate(Activation::Window(0)), "a window: as Enter");
}

#[test]
fn shift_enter_on_an_app_row_opens_it_as_enter_does() {
    let mut l = launcher();
    l.key(Key::Tab);
    l.key(Key::Down); // Firefox
    let enter = l.key(Key::Enter);
    assert_eq!(enter, activate(Activation::App { index: 0, action: None }));
    assert_eq!(l.key(Key::ShiftEnter), enter);
}

#[test]
fn ctrl_c_on_an_app_row_does_nothing() {
    let mut l = launcher();
    l.key(Key::Tab);
    l.key(Key::Down);
    assert_eq!(l.key(Key::CtrlC), Outcome::Nothing);
}

#[test]
fn commands_mode_runs_the_selection_or_the_typed_text() {
    let mut l = launcher();
    typed(&mut l, ">");
    typed(&mut l, "hto");
    assert_eq!(l.key(Key::Enter), activate(Activation::Command { index: 2, terminal: true }), "htop selected: held in the terminal");
    assert_eq!(
        l.key(Key::CtrlEnter),
        activate(Activation::Command { index: 2, terminal: false }),
        "detached, by itself: never through sh -c"
    );
    typed(&mut l, "p -d 5");
    assert_eq!(
        l.key(Key::Enter),
        activate(Activation::Shell { text: "htop -d 5".into(), terminal: true }),
        "whitespace: the shell, held in the terminal"
    );
    assert_eq!(l.key(Key::CtrlEnter), activate(Activation::Shell { text: "htop -d 5".into(), terminal: false }), "detached");
    l.key(Key::CtrlU);
    typed(&mut l, "zzzz");
    assert_eq!(l.key(Key::Enter), activate(Activation::Shell { text: "zzzz".into(), terminal: true }), "no selection: the shell");
    l.key(Key::CtrlU);
    typed(&mut l, "  ");
    assert_eq!(l.key(Key::Enter), Outcome::Nothing, "blanks only: nothing to run");
    let mut empty = Launcher::for_apps(LauncherConfig::default(), vec![], History::empty(200), NOW);
    typed(&mut empty, ">");
    assert_eq!(empty.key(Key::Enter), Outcome::Nothing, "empty query, no catalog: nothing to run");
}

#[test]
fn script_mode_enter_returns_typed_text_when_nothing_matches() {
    let mut s = Launcher::for_script(LauncherConfig::default(), Some("Target".into()), vec![]);
    assert_eq!(s.prompt.as_deref(), Some("Target"));
    assert_eq!(s.key(Key::Enter), Outcome::Nothing, "no line, nothing typed");
    typed(&mut s, "10.0.0.1");
    assert_eq!(s.key(Key::Enter), choose("10.0.0.1", None), "free text (my-menu's prompts)");
    let mut s = Launcher::for_script(LauncherConfig::default(), None, vec!["alpha".into(), "beta".into()]);
    assert_eq!(sources(&s), [Source::Line(0), Source::Line(1)]);
    typed(&mut s, "bet");
    assert_eq!(s.key(Key::Enter), choose("beta", Some(1)), "the matching line, as shown");
    typed(&mut s, "zzz");
    assert_eq!(s.key(Key::Enter), choose("betzzz", None), "nothing matches: the typed text");
    assert_eq!(s.key(Key::CtrlEnter), choose("betzzz", None), "Ctrl+Enter as Enter");
    assert_eq!(s.key(Key::Escape), Outcome::Close);
}

/// `--index`: the line's position in the client's order survives the filtering and the
/// ranking (a fuzzy score puts "gamma" first here, at results[0]).
#[test]
fn a_chosen_line_keeps_its_position_on_stdin_through_filtering() {
    let lines = ["alpha", "beta", "gamma", "delta", "gamma"].map(String::from).to_vec();
    let mut s = Launcher::for_dmenu(
        LauncherConfig::default(),
        None,
        lines,
        DmenuFlags { index: true, password: false, visible: None, columns: false },
    );
    typed(&mut s, "gam");
    assert_eq!(sources(&s), [Source::Line(2), Source::Line(4)], "the two gammas, in input order");
    assert_eq!(s.key(Key::Down), Outcome::Redraw);
    assert_eq!(s.key(Key::Enter), choose("gamma", Some(4)), "the second gamma: duplicates told apart by position");
    let mut s = Launcher::for_dmenu(LauncherConfig::default(), None, ["a b", "b"].map(String::from).to_vec(), DmenuFlags::default());
    typed(&mut s, "b");
    assert_eq!(sources(&s), [Source::Line(1), Source::Line(0)], "the exact match ranks first");
    assert_eq!(s.click(0, false), choose("b", Some(1)), "a click too: the first result is the second line");
}

#[test]
fn a_message_lasts_until_the_next_key() {
    let mut l = launcher();
    l.key(Key::Home); // the top result, whatever it is (ignores the default-selection quirk above)
    l.show_message("firefox: not found".into());
    assert_eq!(l.message.as_deref(), Some("firefox: not found"));
    assert_eq!(l.key(Key::Up), Outcome::Redraw, "nothing moved, but the message goes");
    assert_eq!(l.message, None);
    assert_eq!(l.key(Key::Up), Outcome::Nothing);
}

/// `click`, like `key`, must turn a `Nothing` into a `Redraw` when it clears a message:
/// otherwise the error line would linger on screen until some other key is pressed, even
/// though the click itself already invalidated it. A blank query in Commands mode gives a
/// click that selects a real row yet still activates nothing (`primary`'s own `Shell`
/// branch, blank text: Enter activates nothing) — the one way to reach `Nothing`
/// from `click` without the index guard itself already rejecting it.
#[test]
fn clicking_clears_a_message_and_redraws_even_when_nothing_else_changes() {
    let mut l = launcher();
    typed(&mut l, ">"); // Commands mode
    typed(&mut l, "  "); // blank query: still lists every command (the empty-query order)
    l.show_message("oops".into());
    assert_eq!(l.click(0, false), Outcome::Redraw, "nothing to run on a blank query, but the message still clears");
    assert_eq!(l.message, None);
}

// ---- the clipboard history (clipboard history) ----

fn clip(id: u64, text: &str, pinned: bool) -> ClipRow {
    ClipRow { id, preview: text.into(), first: text.lines().next().unwrap_or_default().into(), more_lines: 0, line_break: false, pinned }
}

fn rows3() -> Vec<ClipRow> {
    vec![clip(10, "alpha", true), clip(11, "buy milk", false), clip(12, "token 1234", false)]
}

fn clipboard_box() -> Launcher {
    Launcher::for_clipboard(LauncherConfig::default(), rows3())
}

/// The All launcher with the history on and `rows3`, the query a bare `"`.
fn clip_prefix_box() -> Launcher {
    let mut l = launcher();
    l.clipboard = Some(Clip::Ready);
    l.set_clips(rows3());
    typed(&mut l, "\"");
    l
}

#[test]
fn a_bare_quote_lists_everything_pinned_first_then_clear() {
    for l in [clipboard_box(), clip_prefix_box()] {
        assert_eq!(sources(&l), [Source::Clip(0), Source::Clip(1), Source::Clip(2), Source::ClipClear]);
    }
}

#[test]
fn clear_is_offered_only_with_an_unpinned_row_and_no_filter() {
    let l = Launcher::for_clipboard(LauncherConfig::default(), vec![clip(1, "a", true)]);
    assert_eq!(sources(&l), [Source::Clip(0)], "only pins: nothing to clear");
    let l = Launcher::for_clipboard(LauncherConfig::default(), vec![]);
    assert!(l.results.is_empty());
}

#[test]
fn typing_filters_by_preview() {
    let mut l = clipboard_box();
    typed(&mut l, "milk");
    assert_eq!(sources(&l), [Source::Clip(1)], "no Clear row with a filter");
    let mut l = clip_prefix_box();
    typed(&mut l, "tok");
    assert_eq!(sources(&l), [Source::Clip(2)]);
}

#[test]
fn matching_sees_the_whole_preview_not_only_the_shown_line() {
    let mut row = clip(1, "first second line", false);
    row.first = "first".into();
    row.more_lines = 1;
    let mut l = Launcher::for_clipboard(LauncherConfig::default(), vec![row]);
    typed(&mut l, "second");
    assert_eq!(sources(&l), [Source::Clip(0)]);
}

#[test]
fn the_quote_is_plain_text_without_the_history() {
    let mut l = launcher();
    typed(&mut l, "\"");
    assert_eq!(l.prefixed(), None);
    l.clipboard = Some(Clip::Ready);
    assert_eq!(l.prefixed().map(|p| p.0), Some(Prefix::Clipboard));
}

#[test]
fn a_configured_mode_prefix_wins_over_the_quote() {
    let mut config = LauncherConfig::default();
    config.prefixes.commands = "\"".into();
    let mut l = Launcher::for_apps(config, windows(), History::empty(200), NOW);
    l.clipboard = Some(Clip::Ready);
    typed(&mut l, "\"");
    assert_eq!((l.mode, l.query.as_str()), (Mode::Commands, ""));
}

#[test]
fn enter_activates_clip_with_its_id() {
    let mut l = clipboard_box();
    l.selected = 1;
    assert_eq!(l.key(Key::Enter), activate(Activation::Clip { id: 11 }));
    let mut l = clip_prefix_box();
    assert_eq!(l.key(Key::Enter), activate(Activation::Clip { id: 10 }));
}

#[test]
fn ctrl_enter_pins_and_stays_open() {
    let mut l = clipboard_box();
    l.selected = 1;
    assert_eq!(l.key(Key::CtrlEnter), Outcome::Edit(ClipEdit::Pin(11)));
    assert!(pinned_by_id(&l, 11));
    assert_eq!(l.key(Key::CtrlEnter), Outcome::Edit(ClipEdit::Pin(11)), "again: unpinned");
    assert!(!pinned_by_id(&l, 11));
    // A right click is the same gesture.
    let at = l.clips.iter().position(|c| c.id == 12).unwrap();
    assert_eq!(l.click(at, true), Outcome::Edit(ClipEdit::Pin(12)));
    assert!(pinned_by_id(&l, 12));
}

fn pinned_by_id(l: &Launcher, id: u64) -> bool {
    l.clips.iter().find(|c| c.id == id).unwrap().pinned
}

fn ids(l: &Launcher) -> Vec<u64> {
    l.clips.iter().map(|c| c.id).collect()
}

#[test]
fn a_new_pin_goes_to_the_head_of_the_pinned_group_and_keeps_the_selection() {
    let mut l = clipboard_box(); // [alpha(pinned), beta, gamma]
    l.selected = 2;
    l.key(Key::CtrlEnter);
    assert_eq!(ids(&l), [12, 10, 11], "most recently pinned first, as the history orders it");
    assert_eq!(l.selected, 0);
    assert_eq!(l.selected_hit().map(|h| h.source), Some(Source::Clip(0)));
    // Unpinning drops it behind the pinned group, the selection following it.
    l.key(Key::CtrlEnter);
    assert_eq!(ids(&l), [10, 12, 11]);
    assert_eq!(l.selected_hit().map(|h| h.source), Some(Source::Clip(1)));
    assert!(!l.clips[1].pinned);
}

#[test]
fn an_eleventh_pin_is_refused_with_a_message() {
    let mut rows: Vec<ClipRow> = (0..MAX_PINS as u64).map(|i| clip(i, &format!("pinned {i}"), true)).collect();
    rows.push(clip(99, "loose", false));
    let mut l = Launcher::for_clipboard(LauncherConfig::default(), rows);
    l.selected = MAX_PINS;
    assert_eq!(l.key(Key::CtrlEnter), Outcome::Redraw);
    assert_eq!(l.message.as_deref(), Some("at most 10 pins"));
    assert!(!l.clips[MAX_PINS].pinned);
    // Unpinning one still works at the limit.
    l.selected = 0;
    assert_eq!(l.key(Key::CtrlEnter), Outcome::Edit(ClipEdit::Pin(0)));
}

#[test]
fn delete_removes_the_row_and_stays_open() {
    let mut l = clipboard_box();
    l.selected = 1;
    assert_eq!(l.key(Key::Delete), Outcome::Edit(ClipEdit::Delete(11)));
    assert_eq!(l.clips.iter().map(|c| c.id).collect::<Vec<_>>(), [10, 12]);
    assert_eq!(sources(&l), [Source::Clip(0), Source::Clip(1), Source::ClipClear]);
    assert_eq!(l.selected, 1, "the next row takes the place");
    // The last row deleted: the selection stays in range.
    l.selected = 1;
    assert_eq!(l.key(Key::Delete), Outcome::Edit(ClipEdit::Delete(12)));
    assert!(l.selected < l.results.len());
    // The Clear row and a row-less box: nothing to delete.
    let mut l = clipboard_box();
    l.selected = 3;
    assert_eq!(l.key(Key::Delete), Outcome::Nothing);
    let mut l = launcher();
    assert_eq!(l.key(Key::Delete), Outcome::Nothing);
}

#[test]
fn deleting_a_pinned_row_is_allowed_and_the_last_unpinned_takes_clear_with_it() {
    let mut l = clipboard_box();
    assert_eq!(l.key(Key::Delete), Outcome::Edit(ClipEdit::Delete(10)));
    l.selected = 0;
    l.key(Key::Delete);
    l.key(Key::Delete);
    assert!(l.results.is_empty(), "no row, no Clear row");
    assert_eq!(l.key(Key::Delete), Outcome::Nothing);
}

#[test]
fn clear_asks_then_needs_a_second_enter_after_0_4_s() {
    let t = Instant::now();
    let mut l = clipboard_box();
    l.selected = 3;
    l.set_now(t);
    assert_eq!(l.key(Key::Enter), Outcome::Redraw);
    assert!(l.clear_question());
    l.set_now(t + Duration::from_millis(200));
    assert_eq!(l.key(Key::Enter), Outcome::Nothing, "a double Enter never confirms");
    l.set_now(t + Duration::from_millis(500));
    assert_eq!(l.key(Key::Enter), Outcome::Edit(ClipEdit::Clear));
    assert_eq!(l.clips.iter().map(|c| c.id).collect::<Vec<_>>(), [10], "only the pinned row stays");
    assert_eq!(sources(&l), [Source::Clip(0)]);
    assert!(!l.clear_question());
}

#[test]
fn clear_confirmation_never_expires() {
    let t = Instant::now();
    let mut l = clipboard_box();
    l.selected = 3;
    l.set_now(t);
    l.key(Key::Enter);
    l.set_now(t + Duration::from_secs(10));
    assert_eq!(l.key(Key::Enter), Outcome::Edit(ClipEdit::Clear), "no 3 s expiry: no timer to redraw it");
}

#[test]
fn the_instant_is_single_use() {
    let t = Instant::now();
    let mut l = clipboard_box();
    // A key that never reads the instant must not leave it for the next event.
    l.set_now(t + Duration::from_secs(1000));
    l.key(Key::Home);
    l.selected = 3;
    assert_eq!(l.key(Key::Enter), Outcome::Redraw, "asks at the real clock, not at a stale instant");
    l.set_now(Instant::now() + Duration::from_millis(500));
    assert_eq!(l.key(Key::Enter), Outcome::Edit(ClipEdit::Clear));
}

#[test]
fn the_instant_is_single_use_after_a_click_too() {
    let mut l = clipboard_box();
    // A click that never reads the instant (a pin) must not leave it for the next click.
    l.set_now(Instant::now() + Duration::from_secs(3600));
    l.click(1, true);
    assert_eq!(l.click(3, false), Outcome::Redraw, "the question is asked at the real clock");
    l.set_now(Instant::now() + Duration::from_secs(10));
    assert_eq!(l.click(3, false), Outcome::Edit(ClipEdit::Clear), "a stale instant would still be in the future");
}

#[test]
fn any_other_key_or_click_cancels_the_clear_question() {
    let t = Instant::now();
    for cancel in [Key::Up, Key::Char('x'), Key::CtrlEnter, Key::Delete, Key::Home] {
        let mut l = clipboard_box();
        l.selected = 3;
        l.set_now(t);
        l.key(Key::Enter);
        assert!(l.clear_question());
        let o = l.key(cancel);
        assert_ne!(o, Outcome::Nothing, "{cancel:?}: the cancelled question is redrawn");
        assert!(!l.clear_question(), "{cancel:?}");
    }
    let mut l = clipboard_box();
    l.selected = 3;
    l.set_now(t);
    l.key(Key::Enter);
    l.set_now(t + Duration::from_millis(500));
    l.key(Key::Up);
    l.key(Key::Down);
    assert_ne!(l.key(Key::Enter), Outcome::Edit(ClipEdit::Clear), "a key between the two cancelled it");
    // A click on another row cancels too.
    let mut l = clipboard_box();
    l.set_now(t);
    l.click(3, false);
    assert!(l.clear_question());
    l.click(0, true);
    assert!(!l.clear_question());
}

#[test]
fn clipboard_mode_has_no_modes_row_and_tab_does_nothing() {
    let mut l = clipboard_box();
    assert!(!l.has_modes());
    assert_eq!(l.key(Key::Tab), Outcome::Nothing);
    assert_eq!(l.key(Key::BackTab), Outcome::Nothing);
    assert_eq!(l.mode, Mode::Clipboard);
    assert!(!Mode::CYCLE.contains(&Mode::Clipboard));
    assert_eq!(l.click_mode(Mode::All), Outcome::Nothing);
}

#[test]
fn clipboard_mode_ignores_the_quote_prefix_and_reads_the_query_as_the_filter() {
    let mut l = clipboard_box();
    l.clipboard = Some(Clip::Ready);
    typed(&mut l, "milk");
    assert_eq!(l.prefixed(), None);
    assert_eq!(sources(&l), [Source::Clip(1)]);
}

#[test]
fn dropping_the_model_wipes_the_previews() {
    let mut rows = rows3();
    wipe_clips(&mut rows);
    assert!(rows.iter().all(|r| r.preview.is_empty() && r.first.is_empty()));
    let src = include_str!("../mod.rs");
    let drop_impl = src.split("impl Drop for Launcher").nth(1).unwrap();
    assert!(drop_impl.contains("wipe_clips(&mut self.clips)"), "Drop must call wipe_clips");
}

#[test]
fn a_held_enter_on_clear_neither_asks_nor_confirms() {
    let t = Instant::now();
    let mut l = clipboard_box();
    l.selected = 3;
    l.set_now(t);
    assert_eq!(l.key_repeat(Key::Enter, true), Outcome::Nothing);
    assert!(!l.clear_question(), "a repeat never asks");
    l.key(Key::Enter);
    l.set_now(t + Duration::from_millis(700));
    assert_eq!(l.key_repeat(Key::Enter, true), Outcome::Nothing, "the auto-repeat never confirms");
    assert!(l.clear_question(), "and leaves the question standing");
    l.set_now(t + Duration::from_millis(800));
    assert_eq!(l.key(Key::Enter), Outcome::Edit(ClipEdit::Clear), "a fresh press does");
}

#[test]
fn held_ctrl_enter_and_delete_do_nothing_on_a_history_row_but_arrows_repeat() {
    let mut l = clipboard_box();
    l.selected = 1;
    assert_eq!(l.key_repeat(Key::CtrlEnter, true), Outcome::Nothing);
    assert_eq!(l.key_repeat(Key::Delete, true), Outcome::Nothing);
    assert_eq!(l.clips.len(), 3);
    assert!(!l.clips[1].pinned);
    assert_eq!(l.key_repeat(Key::Down, true), Outcome::Redraw, "movement still repeats");
    assert!(matches!(l.key_repeat(Key::Delete, false), Outcome::Edit(ClipEdit::Delete(_))));
}

#[test]
fn the_wheel_cancels_the_clear_question() {
    let mut l = clipboard_box();
    l.selected = 3;
    l.set_now(Instant::now());
    l.key(Key::Enter);
    assert!(l.clear_question());
    assert_ne!(l.scroll(-1), Outcome::Nothing);
    assert!(!l.clear_question());
    l.selected = 3;
    l.set_now(Instant::now());
    l.key(Key::Enter);
    assert_eq!(l.scroll(1), Outcome::Redraw, "clamped at the end, yet the cancelled question is redrawn");
    assert!(!l.clear_question());
}

#[test]
fn unpinning_puts_the_row_where_the_history_lists_it() {
    let mut l = clipboard_box();
    // alpha pinned; 11, 12 not. Pin 12 then unpin it: the history lists it first among the rest.
    l.selected = 2;
    l.key(Key::CtrlEnter);
    assert_eq!(l.clips.iter().map(|c| c.id).collect::<Vec<_>>(), [12, 10, 11]);
    let i = l.clips.iter().position(|c| c.id == 12).unwrap();
    l.selected = l.results.iter().position(|h| h.source == Source::Clip(i)).unwrap();
    l.key(Key::CtrlEnter);
    assert_eq!(l.clips.iter().map(|c| c.id).collect::<Vec<_>>(), [10, 12, 11], "pinned first, then the unpinned head");
}

/// A new Tools catalog forgets what the ranker had prepared, or its frecency and
/// name ranks would index the old rows.
#[test]
fn set_tools_forgets_the_prepared_catalog() {
    use crate::tools::catalog::Catalog as ToolsCatalog;
    use crate::tools::catalog::context::Context;
    let build = |text: &str| {
        let config = LauncherConfig::from_text(text).unwrap();
        ToolsCatalog::build(&config.tools, &Context::default(), &mut |_| {})
    };
    let one = "[tools]\nbuiltins = false\n[[tools.entry]]\nname = \"Alpha\"\nrun = [\"x\"]\n";
    let other = "[tools]\nbuiltins = false\n[[tools.entry]]\nname = \"Omega\"\nrun = [\"x\"]\n";
    let mut l = launcher();
    l.set_tools(build(one));
    typed(&mut l, "a");
    let after_first = l.ranker.preparations();
    typed(&mut l, "l");
    assert_eq!(l.ranker.preparations(), after_first, "a keystroke prepares nothing again");
    l.set_tools(build(other));
    assert_eq!(l.ranker.preparations(), after_first + 1, "the new catalog is prepared once");
    assert!(sources(&l).iter().all(|s| !matches!(s, Source::Tool(_))), "Omega does not match \"al\": no stale row from Alpha");
}
