use crate::state::launcher::*;
use alpheus_config::launcher::source_config::SourceConfig;
use alpheus_launcher_kit::desktop::desktop_action::DesktopAction;
use alpheus_launcher_kit::desktop::desktop_entry::DesktopEntry;
use alpheus_launcher_kit::sources::source_entry::SourceEntry;
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub(super) const NOW: u64 = 1_800_000_000;

pub(super) fn app(id: &str, name: &str, actions: &[&str]) -> DesktopEntry {
    DesktopEntry {
        id: id.into(),
        path: PathBuf::from(format!("/usr/share/applications/{id}")),
        name: name.into(),
        generic_name: None,
        comment: None,
        keywords: vec![],
        icon: None,
        exec: name.to_lowercase(),
        terminal: false,
        startup_wm_class: None,
        actions: actions
            .iter()
            .map(|a| DesktopAction { key: a.to_lowercase().replace(' ', "-"), name: a.to_string(), exec: "x".into() })
            .collect(),
    }
}

pub(super) fn catalog() -> Catalog {
    Catalog {
        apps: vec![
            app("org.mozilla.firefox.desktop", "Firefox", &["New Window", "New Private Window"]),
            app("org.gnome.Nautilus.desktop", "Files", &[]),
            app("fish.desktop", "Fish", &[]),
        ],
        commands: vec!["fd".into(), "fish".into(), "htop".into()],
    }
}

fn window(selector: &str, class: &str, title: &str) -> Toplevel {
    Toplevel { selector: selector.into(), class: class.into(), title: title.into(), workspace: "1".into(), focused: false, pid: None }
}

pub(super) fn windows() -> Vec<Toplevel> {
    vec![window("id:1", "foot", "fish shell"), window("id:2", "firefox", "Mail"), window("id:3", "foot", "notes")]
}

pub(super) fn launcher() -> Launcher {
    let mut l = Launcher::for_apps(LauncherConfig::default(), windows(), History::empty(200), NOW);
    l.set_catalog(catalog());
    l
}

pub(super) fn typed(l: &mut Launcher, text: &str) {
    for c in text.chars() {
        l.key(Key::Char(c));
    }
}

pub(super) fn sources(l: &Launcher) -> Vec<Source> {
    l.results.iter().map(|h| h.source).collect()
}

pub(super) fn activate(a: Activation) -> Outcome {
    Outcome::Activate(a)
}

#[test]
fn opens_on_windows_before_the_catalog_arrives() {
    let l = Launcher::for_apps(LauncherConfig::default(), windows(), History::empty(200), NOW);
    assert_eq!((l.mode, l.query.as_str(), l.selected, l.top, l.catalog.is_none()), (Mode::All, "", 0, 0, true));
    assert_eq!(sources(&l), [Source::Window(0), Source::Window(1), Source::Window(2)]);
    assert!(!l.is_script());
}

/// The bug of 2026-10-05: the catalog arrives after the first window has been
/// auto-selected; without this fix, identity-preserving reselection kept that window
/// selected even though apps now rank above it, so a hasty Enter focused a window instead
/// of launching the most-used app.
#[test]
fn a_catalog_arriving_before_the_user_moves_selects_the_top_result() {
    let mut l = Launcher::for_apps(LauncherConfig::default(), windows(), History::empty(200), NOW);
    assert_eq!(l.selected_hit().map(|h| h.source), Some(Source::Window(0)), "windows only: the first one");
    l.set_catalog(catalog());
    assert_eq!(
        l.selected_hit().map(|h| h.source),
        Some(Source::App(1)),
        "apps now rank above windows (empty query): the top one, not the window kept by identity"
    );
}

#[test]
fn once_the_user_has_moved_a_catalog_update_keeps_the_chosen_item() {
    let mut l = Launcher::for_apps(LauncherConfig::default(), windows(), History::empty(200), NOW);
    assert_eq!(l.key(Key::Down), Outcome::Redraw);
    assert_eq!(l.selected_hit().map(|h| h.source), Some(Source::Window(1)));
    l.set_catalog(catalog());
    assert_eq!(l.selected_hit().map(|h| h.source), Some(Source::Window(1)), "moved already: kept by identity, as before");
}

/// A click is navigation too, like the keys `move_by` covers (2026-10-05's rule):
/// only `query_changed` (typing, a mode switch) resets to the top, never a click.
#[test]
fn clicking_counts_as_moved_a_catalog_update_keeps_the_chosen_item() {
    let mut l = Launcher::for_apps(LauncherConfig::default(), windows(), History::empty(200), NOW);
    l.click(1, false);
    assert_eq!(l.selected_hit().map(|h| h.source), Some(Source::Window(1)));
    assert!(l.moved, "a click counts as navigation");
    l.set_catalog(catalog());
    assert_eq!(l.selected_hit().map(|h| h.source), Some(Source::Window(1)), "clicked already: kept by identity");
}

/// Typing never counts as moved, even when it reshuffles the results (2026-10-05):
/// only navigation does. Discriminates from "kept by identity" by giving the selected
/// window a new, non-zero position after the update: a third window sorts before it once
/// it arrives, so "kept by identity" and "back to the top" name different windows.
#[test]
fn typing_does_not_count_as_moved_an_update_still_lands_on_top() {
    let w1 = window("a", "term", "abc-zzz");
    let w2 = window("b", "term", "abc-aaa");
    let mut l = Launcher::for_apps(LauncherConfig::default(), vec![w1.clone(), w2.clone()], History::empty(200), NOW);
    typed(&mut l, "abc");
    assert_eq!(sources(&l), [Source::Window(1), Source::Window(0)], "abc-aaa ranks first by name");
    assert_eq!(l.selected_hit().map(|h| h.source), Some(Source::Window(1)), "typing selects the new top result");
    let w3 = window("c", "term", "abc-000");
    l.set_windows(vec![w1, w2, w3]);
    assert_eq!(sources(&l), [Source::Window(2), Source::Window(1), Source::Window(0)], "abc-000 now ranks first");
    assert_eq!(
        l.selected_hit().map(|h| h.source),
        Some(Source::Window(2)),
        "typing never counts as moved: the update lands back on the new top, not kept by identity"
    );
}

/// Down pins a window; then typing refilters — which resets `moved` — so a catalog that
/// arrives afterwards lands back on top, not on the window the Down had pinned.
#[test]
fn down_then_typing_then_a_catalog_update_gives_the_top_result() {
    let mut l = Launcher::for_apps(LauncherConfig::default(), windows(), History::empty(200), NOW);
    assert_eq!(l.key(Key::Down), Outcome::Redraw);
    assert_eq!(l.selected_hit().map(|h| h.source), Some(Source::Window(1)), "Down pins the second window");
    typed(&mut l, "f");
    l.set_catalog(catalog());
    assert_eq!(l.selected, 0, "typing reset `moved`: the catalog update lands on top, not on the pinned window");
}

/// `move_by` must not set `moved` on an empty list: there is nothing to navigate to, and a
/// stray `moved = true` would make the very next catalog update keep a now-meaningless
/// selection index instead of landing on top.
#[test]
fn up_on_an_empty_list_does_not_set_moved() {
    let mut l = Launcher::for_apps(LauncherConfig::default(), vec![], History::empty(200), NOW);
    assert!(l.results.is_empty(), "no windows, no catalog yet");
    assert_eq!(l.key(Key::Up), Outcome::Nothing);
    assert!(!l.moved, "nothing to navigate: moved must stay false");
}

/// A clamped move (already at the top or bottom result: `to == self.selected`) is a no-op
/// and must not set `moved` either, or a later catalog/window update would wrongly treat a
/// boundary bump as a deliberate choice and stop landing on top (2026-10-05).
#[test]
fn a_clamped_move_at_an_edge_does_not_set_moved() {
    let mut l = launcher(); // 3 apps + 3 windows, selection starts on top
    assert_eq!(l.key(Key::Up), Outcome::Nothing, "already at the top: no wrap");
    assert!(!l.moved, "a clamped move changed nothing: must not count as navigation");
    assert_eq!(l.key(Key::End), Outcome::Redraw, "End actually moves the selection");
    assert!(l.moved, "a real move: counts");
    assert_eq!(l.key(Key::Down), Outcome::Nothing, "already at the bottom: no wrap");
}

#[test]
fn typing_filters_resets_the_selection_and_clears_the_message() {
    let mut l = launcher();
    l.key(Key::Down);
    l.show_message("firefox: not found".into());
    assert_eq!(l.key(Key::Char('f')), Outcome::Redraw);
    assert_eq!((l.query.as_str(), l.selected, l.message.as_deref()), ("f", 0, None));
    typed(&mut l, "iref");
    assert_eq!(sources(&l), [Source::App(0), Source::Window(1)], "the app, then the Firefox window");
    assert_eq!(l.key(Key::Backspace), Outcome::Redraw);
    assert_eq!(l.query, "fire");
}

pub(super) fn choose(text: &str, line: Option<usize>) -> Outcome {
    activate(Activation::Choose { text: text.into(), line })
}

/// `--visible N`: the first N lines on an empty query, every line once typing.
#[test]
fn visible_lists_the_first_lines_on_an_empty_query_and_searches_them_all() {
    let lines = ["Captures", "Affichage", "Captures · Zone", "Affichage · Luminosité · 50%"].map(String::from).to_vec();
    let flags = |index, visible| DmenuFlags { index, password: false, visible, columns: false };
    let mut s = Launcher::for_dmenu(LauncherConfig::default(), None, lines.clone(), flags(false, Some(2)));
    assert_eq!(sources(&s), [Source::Line(0), Source::Line(1)]);
    typed(&mut s, "lumi");
    assert_eq!(sources(&s), [Source::Line(3)], "typing searches every line");
    s.key(Key::CtrlU);
    assert_eq!(sources(&s), [Source::Line(0), Source::Line(1)], "back to the first two");
    typed(&mut s, " ");
    assert_eq!(sources(&s), [Source::Line(0), Source::Line(1)], "a lone space is no search (no atom): still the first two");
    s.key(Key::CtrlU);
    typed(&mut s, "a");
    assert_eq!(s.results.len(), 4, "a typed query matching more than N lines lists all of them");
    let mut s = Launcher::for_dmenu(LauncherConfig::default(), None, lines.clone(), flags(true, Some(2)));
    typed(&mut s, "zone");
    assert_eq!(s.key(Key::Enter), choose("Captures · Zone", Some(2)), "its position among all the lines");
    let none = Launcher::for_dmenu(LauncherConfig::default(), None, lines.clone(), flags(false, Some(0)));
    assert!(none.results.is_empty(), "--visible 0: nothing until typing");
    let all = Launcher::for_dmenu(LauncherConfig::default(), None, lines, flags(false, Some(99)));
    assert_eq!(all.results.len(), 4, "N above the line count: every line");
}

/// `--password`: no list (the lines are dropped at open, nothing is ranked or shown), Enter
/// returns the typed text as is, spaces included; nothing typed → nothing.
#[test]
fn password_mode_has_no_list_and_returns_the_typed_text() {
    let lines = ["alpha", "beta"].map(String::from).to_vec();
    let mut s = Launcher::for_dmenu(
        LauncherConfig::default(),
        Some("Key: ".into()),
        lines,
        DmenuFlags { index: false, password: true, visible: None, columns: false },
    );
    assert!(s.password && s.lines.is_empty() && s.results.is_empty(), "no list");
    assert_eq!(s.key(Key::Enter), Outcome::Nothing, "nothing typed");
    typed(&mut s, " al pha");
    assert!(s.results.is_empty(), "nothing filtered either: {:?}", sources(&s));
    assert_eq!(s.ranker.preparations(), 0, "never ranked: no nucleo pattern built from the secret");
    assert_eq!(s.key(Key::Down), Outcome::Nothing);
    assert_eq!(s.key(Key::Enter), choose(" al pha", None));
    assert_eq!(s.key(Key::CtrlEnter), choose(" al pha", None));
}

#[test]
fn catalog_arriving_after_typing_refilters_and_clamps() {
    let mut l = Launcher::for_apps(LauncherConfig::default(), windows(), History::empty(200), NOW);
    typed(&mut l, "fi");
    assert_eq!(sources(&l), [Source::Window(0), Source::Window(1)], "windows only before the scan");
    assert_eq!(l.key(Key::Down), Outcome::Redraw);
    assert_eq!(l.key(Key::Down), Outcome::Nothing, "two results: clamped");
    l.key(Key::Up); // back on "fish shell"
    l.set_catalog(catalog());
    assert_eq!(l.query, "fi", "typing kept");
    assert_eq!(l.results.len(), 5, "apps refiltered: {:?}", sources(&l));
    assert_eq!(l.selected_hit().map(|h| h.source), Some(Source::Window(0)), "the selected window is still selected");
    assert_eq!(l.selected, 4, "now below the apps that outrank it: {:?}", sources(&l));
    l.key(Key::End);
    let last = l.results.len() - 1;
    assert_eq!(l.selected, last);
    l.set_windows(vec![]);
    assert!(l.selected < l.results.len(), "selection in range after the list shrank");
    l.set_list_rows(1);
    l.key(Key::End);
    l.set_catalog(Catalog::default());
    assert_eq!((l.selected, l.top), (0, 0), "nothing left: back to the top");
    assert!(l.results.is_empty());
}

#[test]
fn a_window_list_change_keeps_the_selected_window() {
    let mut l = launcher();
    l.key(Key::Tab);
    l.key(Key::Tab); // Windows mode: only windows listed
    l.key(Key::Down);
    l.key(Key::Down); // Window(2), "notes"
    let mut w = windows();
    w[0].title = "fish — vim".into();
    l.set_windows(w);
    assert_eq!(l.selected_hit().map(|h| h.source), Some(Source::Window(2)));
}

/// The selection is kept by identity (`Toplevel::selector`), not by its old index: a
/// window opening before the selected one shifts every later window's index by one, which
/// an index-based `Source::Window(2)` comparison would silently land on the wrong window.
#[test]
fn a_window_inserted_before_the_selected_one_keeps_it_selected() {
    let mut l = launcher();
    l.key(Key::Tab);
    l.key(Key::Tab); // Windows mode: only windows listed
    l.key(Key::Down);
    l.key(Key::Down); // Window(2), "notes" (selector "id:3")
    let mut w = windows();
    w.insert(0, window("id:0", "foot", "zzz-new"));
    l.set_windows(w);
    assert_eq!(l.selected_hit().map(|h| h.source), Some(Source::Window(3)), "shifted by the insertion, but still \"notes\"");
}

/// `set_windows` must call `ranker.forget_windows()`, not the full `forget()`: a title
/// edit with the window count unchanged still has to refresh `window_name_rank` (the tie
/// break below), without re-walking the whole history for the catalog's own frecency.
/// Both windows share a class so their class score ties exactly: only the name decides.
#[test]
fn a_title_change_refreshes_the_name_order_with_the_same_window_count() {
    let mut l = Launcher::for_apps(
        LauncherConfig::default(),
        vec![window("id:1", "term", "bbb-window"), window("id:2", "term", "aaa-window")],
        History::empty(200),
        NOW,
    );
    typed(&mut l, "term");
    assert_eq!(sources(&l), [Source::Window(1), Source::Window(0)], "aaa-window ranks first by name");
    let mut w = l.windows.clone();
    w[1].title = "zzz-window".into();
    l.set_windows(w);
    assert_eq!(sources(&l), [Source::Window(0), Source::Window(1)], "same count: the renamed window now sorts after its new title");
}

#[test]
fn a_window_list_change_refreshes_what_each_window_belongs_to() {
    let mut l = launcher();
    typed(&mut l, "files");
    assert_eq!(sources(&l), [Source::App(1)], "no window of Files yet");
    let mut w = windows();
    w[1].class = "org.gnome.Nautilus".into(); // same length, another app
    l.set_windows(w);
    assert_eq!(sources(&l), [Source::App(1), Source::Window(1)], "the window now belongs to Files, below its row");
    let mut c = catalog();
    c.apps[1].name = "Fichiers".into();
    c.apps[1].exec = "nautilus".into();
    l.set_catalog(c);
    assert!(sources(&l).is_empty(), "a new catalog, same length: matched again ({:?})", sources(&l));
}

#[test]
fn clicks_and_wheel() {
    let mut l = launcher();
    assert_eq!(l.click(1, false), activate(Activation::App { index: 0, action: None }), "result 1: Firefox (All, empty query)");
    assert_eq!(l.selected, 1);
    assert_eq!(l.click(1, true), activate(Activation::App { index: 0, action: Some(0) }), "secondary click: its action");
    assert_eq!(l.click(99, false), Outcome::Nothing, "below the last result");
    assert_eq!(l.click_mode(Mode::Commands), Outcome::Redraw);
    assert_eq!(l.mode, Mode::Commands);
    assert_eq!(l.click_mode(Mode::Commands), Outcome::Nothing, "already there");
    assert_eq!(l.click_mode(Mode::Script), Outcome::Nothing, "never into Script");
    assert_eq!(sources(&l)[0], Source::Command(0), "fd, alphabetically first");
    assert_eq!(l.click(0, false), activate(Activation::Command { index: 0, terminal: true }), "clicking a command row runs it");
    assert_eq!(l.scroll(2), Outcome::Redraw);
    assert_eq!(l.selected, 2);
    assert_eq!(l.scroll(10), Outcome::Nothing, "clamped at the last command");
    l.scroll(-10);
    assert_eq!(l.selected, 0);
}

fn entries(lines: &[&str]) -> Entries {
    let outils = SourceConfig {
        name: "Outils".into(),
        list: alpheus_common::exec::argv::Argv::fixed(&["my-menu", "--list"]),
        run: alpheus_common::exec::argv::Argv::fixed(&["my-menu", "{line}"]),
    };
    Entries { sources: vec![outils], items: lines.iter().map(|l| SourceEntry::new(0, l)).collect() }
}

#[test]
fn entries_show_on_a_typed_query_and_enter_runs_them() {
    let mut l = launcher();
    l.set_entries(entries(&["Apparence · Schéma couleurs · Vibrant", "Captures · Zone", "Verrouiller"]));
    assert!(!sources(&l).iter().any(|s| matches!(s, Source::Entry(_))), "empty query: today's list");
    typed(&mut l, "vibrant");
    assert_eq!(sources(&l), [Source::Entry(0)]);
    assert_eq!(l.key(Key::Enter), activate(Activation::Entry(0)));
    assert_eq!(l.key(Key::CtrlEnter), activate(Activation::Entry(0)), "Ctrl+Enter does the same");
    l.key(Key::CtrlU);
    typed(&mut l, ">vibrant");
    assert!(sources(&l).is_empty(), "behind a prefix: never");
}

#[test]
fn entries_arriving_after_typing_join_the_results() {
    let mut l = launcher();
    typed(&mut l, "zone");
    assert!(sources(&l).is_empty());
    l.set_entries(entries(&["Captures · Zone"]));
    assert_eq!(sources(&l), [Source::Entry(0)]);
}

#[test]
fn a_moved_selection_stays_on_its_entry_when_entries_arrive_again() {
    let mut l = launcher();
    l.set_entries(entries(&["Zone A", "Zone B"]));
    typed(&mut l, "zone");
    assert_eq!(sources(&l), [Source::Entry(0), Source::Entry(1)]);
    l.key(Key::Down);
    l.set_entries(entries(&["Zone B", "Zone A"]));
    assert_eq!(sources(&l), [Source::Entry(1), Source::Entry(0)], "ranked again: \"Zone A\" (now index 1) first");
    assert_eq!(l.selected_hit().map(|h| h.source), Some(Source::Entry(0)), "still \"Zone B\", now index 0");
}

fn focused(mut w: Toplevel) -> Toplevel {
    w.focused = true;
    w
}

/// The backends' order: the previous window first, the focused one last.
fn three() -> Vec<Toplevel> {
    vec![window("id:2", "foot", "prev"), window("id:1", "foot", "older"), focused(window("id:3", "foot", "cur"))]
}

fn switcher() -> Launcher {
    Launcher::for_windows(LauncherConfig::default(), three())
}

#[test]
fn the_switcher_opens_on_the_previous_window() {
    let mut l = switcher();
    assert_eq!(l.selected_hit().map(|h| h.source), Some(Source::Window(0)));
    assert_eq!(l.key(Key::Enter), Outcome::Activate(Activation::Window(0)));
    assert_eq!(l.mode, Mode::Windows);
    assert!(l.is_switcher());
    assert!(l.catalog.is_none());
}

#[test]
fn step_moves_down_and_wraps() {
    let mut l = switcher();
    for want in [1, 2, 0] {
        assert_eq!(l.step(1), Outcome::Redraw);
        assert_eq!(l.selected, want);
    }
    assert_eq!(l.step(-1), Outcome::Redraw);
    assert_eq!(l.selected, 2);
}

#[test]
fn tab_steps_in_the_switcher_and_never_switches_mode() {
    let mut l = switcher();
    assert_eq!(l.key(Key::Tab), Outcome::Redraw);
    assert_eq!(l.selected, 1);
    assert_eq!(l.key(Key::BackTab), Outcome::Redraw);
    assert_eq!(l.selected, 0);
    assert_eq!(l.click_mode(Mode::All), Outcome::Nothing);
    assert_eq!(l.mode, Mode::Windows);
    assert!(l.is_switcher());
}

#[test]
fn stepping_wraps_and_survives_a_window_update() {
    let mut l = switcher();
    let mut w = vec![window("id:4", "foot", "new")];
    w.extend(three());
    l.set_windows(w);
    assert_eq!(l.selected, 0, "before any step, the top");
    l.step(1);
    let selector = |l: &Launcher| match l.selected_hit().map(|h| h.source) {
        Some(Source::Window(i)) => l.windows[i].selector.clone(),
        other => panic!("{other:?}"),
    };
    assert_eq!(selector(&l), "id:2");
    l.step(1);
    assert_eq!(selector(&l), "id:1");
    let mut w = three();
    w.reverse();
    l.set_windows(w);
    assert_eq!(selector(&l), "id:1", "kept by identity");
    l.set_windows(vec![window("id:2", "foot", "prev"), focused(window("id:3", "foot", "cur"))]);
    assert_eq!(l.selected, 0, "closed: back to the top");
}

#[test]
fn a_switcher_with_no_window_or_one() {
    let mut l = Launcher::for_windows(LauncherConfig::default(), vec![]);
    assert_eq!(l.step(1), Outcome::Nothing);
    assert_eq!(l.key(Key::Enter), Outcome::Nothing);
    let mut l = Launcher::for_windows(LauncherConfig::default(), vec![focused(window("id:3", "foot", "cur"))]);
    assert_eq!(l.selected_hit().map(|h| h.source), Some(Source::Window(0)));
    assert_eq!(l.step(1), Outcome::Nothing);
}

#[test]
fn step_works_on_the_filtered_results_not_on_every_window() {
    let w = vec![
        window("id:1", "term", "alpha foo"),
        window("id:2", "term", "bravo bar"),
        window("id:3", "term", "charlie foo"),
        window("id:4", "term", "delta bar"),
    ];
    let mut l = Launcher::for_windows(LauncherConfig::default(), w);
    typed(&mut l, "foo");
    assert_eq!(l.results.len(), 2, "two windows match");
    let at = |l: &Launcher| match l.selected_hit().map(|h| h.source) {
        Some(Source::Window(i)) => l.windows[i].selector.clone(),
        other => panic!("{other:?}"),
    };
    assert_eq!(at(&l), "id:1");
    assert_eq!(l.step(1), Outcome::Redraw);
    assert_eq!(at(&l), "id:3");
    assert_eq!(l.step(1), Outcome::Redraw);
    assert_eq!(at(&l), "id:1", "wraps over the two matches, never visiting id:2 or id:4");
    assert_eq!(l.step(-1), Outcome::Redraw);
    assert_eq!(at(&l), "id:3");
}

#[test]
fn a_typed_query_filters_then_steps() {
    let mut l = switcher();
    typed(&mut l, "old");
    assert_eq!(l.results.len(), 1);
    assert_eq!(l.step(1), Outcome::Nothing);
}

pub(super) fn set_at(l: &mut Launcher, t: Instant, ms: u64) {
    l.set_now(t + Duration::from_millis(ms));
}

/// launcher.toml's error is said on the help line at the open, never over another message, and
/// goes at the first key like any message.
#[test]
fn an_ignored_file_is_said_until_the_first_key() {
    let mut l = launcher();
    l.config.ignored = Some("launcher.toml ignored: unknown field `rowz`, line 2".into());
    l.say_ignored();
    assert_eq!(l.message.as_deref(), Some("launcher.toml ignored: unknown field `rowz`, line 2"));
    l.key(Key::Char('f'));
    assert_eq!(l.message, None, "cleared by the first key");
    l.show_message("firefox: not found".into());
    l.say_ignored();
    assert_eq!(l.message.as_deref(), Some("firefox: not found"), "another message stays");
}
