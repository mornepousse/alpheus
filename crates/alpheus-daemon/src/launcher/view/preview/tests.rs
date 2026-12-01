use super::*;
use crate::compositor::Toplevel;
use crate::keys::Key;
use crate::launcher::config::LauncherConfig;
use crate::launcher::desktop::DesktopAction;
use crate::launcher::history::History;
use crate::launcher::view::tests::*;

/// Via the ranker's window → app link (`matching::app_for_window`) when the
/// window's class names a known app, or the class itself otherwise.
#[test]
fn window_preview_names_its_app_via_the_class_link_or_the_class_itself() {
    // Scoped to the preview panel itself (`panel`, not the whole box): the result list on
    // the left also shows app names, which would make a substring check on the whole
    // snapshot pass even if the preview picked the wrong text entirely.
    let mut l = launcher();
    // Not moved yet: the top app is selected first (Alacritty). Past the 4 apps, the
    // Alacritty window: its class is also an app's id.
    keys(&mut l, &[Key::Down, Key::Down, Key::Down, Key::Down]);
    let (b, rows) = draw(&mut l, 120);
    let text = panel(&rows, &b);
    assert!(text.iter().any(|t| t.contains("~/projects — zsh")), "the full title\n{}", snapshot(&rows));
    assert!(text.iter().any(|t| t.contains("Alacritty")), "linked to the Alacritty app by class\n{}", snapshot(&rows));
    l.key(Key::Down); // the firefox window: class "firefox" links to the Firefox app
    let (b, rows) = draw(&mut l, 120);
    let text = panel(&rows, &b);
    assert!(text.iter().any(|t| t.contains("Firefox")), "its app's name, not the raw class \"firefox\"\n{}", snapshot(&rows));
    assert!(!text.iter().any(|t| t.trim() == "firefox"), "not the raw lower-case class\n{}", snapshot(&rows));
    let mut w = windows();
    w.push(Toplevel {
        selector: "id:9".into(),
        class: "unknown-app".into(),
        title: "Mystery".into(),
        workspace: "9".into(),
        focused: false,
        pid: None,
    });
    let mut l2 = Launcher::for_apps(LauncherConfig::default(), w, History::empty(200), NOW);
    l2.set_catalog(catalog());
    // Not moved yet: past the 4 apps and the first 2 windows, the third: "Mystery", linked
    // to no app.
    keys(&mut l2, &[Key::Down, Key::Down, Key::Down, Key::Down, Key::Down, Key::Down]);
    let (b, rows) = draw(&mut l2, 120);
    let text = panel(&rows, &b);
    assert!(text.iter().any(|t| t.contains("unknown-app")), "no linked app: the class itself\n{}", snapshot(&rows));
}

/// 2026-10-05: "its description and binary" even without a `.desktop` Action.
#[test]
fn apps_mode_preview_without_actions_still_shows_description_and_binary() {
    let mut c = catalog();
    c.apps[1].comment = Some("Browse and manage the files on this computer".into()); // Files: no actions
    let mut l = Launcher::for_apps(LauncherConfig::default(), windows(), History::empty(200), NOW);
    l.set_catalog(c);
    keys(&mut l, &[Key::Tab, Key::Down, Key::Down]); // Apps: Alacritty, btop++, Files
    assert_eq!(l.selected_hit().map(|h| h.source), Some(Source::App(1)), "Files");
    let (_, rows) = draw(&mut l, 120);
    insta::assert_snapshot!("apps_preview_no_actions", snapshot(&rows));
}

/// The comment is capped, not the actions — a long comment loses its own
/// tail (ending with "…") rather than pushing "exec:" and the actions off the panel.
#[test]
fn a_long_comment_is_capped_so_the_actions_stay_visible() {
    let mut c = catalog();
    c.apps[0].comment = Some("word ".repeat(60)); // Firefox: many more wrapped lines than the panel has rows
    let mut l = Launcher::for_apps(LauncherConfig::default(), windows(), History::empty(200), NOW);
    l.set_catalog(c);
    keys(&mut l, &[Key::Tab, Key::End]); // Apps: Firefox (last, alphabetically)
    assert_eq!(l.selected_hit().map(|h| h.source), Some(Source::App(0)));
    let (b, rows) = draw(&mut l, 120);
    let text = panel(&rows, &b);
    assert!(text.iter().any(|t| t.contains("New Private Window")), "the action stays visible\n{}", snapshot(&rows));
    assert!(text.iter().any(|t| t.contains("exec: firefox")), "exec stays visible too\n{}", snapshot(&rows));
    assert!(text.iter().any(|t| t.trim_end().ends_with('…')), "the comment's cut is marked\n{}", snapshot(&rows));
}

/// The render-level safety net: `capped_wrap` only bounds the one part of
/// the preview that can grow without limit (a comment, a title); a *fixed* tail longer
/// than the panel itself — many `.desktop` Actions at the smallest `rows` configuration —
/// is not something it caps. `render`'s own check must still mark that cut, not drop it
/// silently.
#[test]
fn an_overflowing_fixed_tail_is_marked_not_dropped_silently() {
    let mut c = catalog();
    c.apps[0].actions = (0..10).map(|i| DesktopAction { key: format!("a{i}"), name: format!("Action {i}"), exec: "x".into() }).collect();
    // interior_rows at its minimum (4): far fewer than the 10 actions alone.
    let config = LauncherConfig { rows: 1, ..LauncherConfig::default() };
    let mut l = Launcher::for_apps(config, windows(), History::empty(200), NOW);
    l.set_catalog(c);
    keys(&mut l, &[Key::Tab, Key::End]); // Apps: Firefox (last, alphabetically), now 10 actions
    assert_eq!(l.selected_hit().map(|h| h.source), Some(Source::App(0)));
    let (b, rows) = draw(&mut l, 120);
    let text = panel(&rows, &b);
    assert!(text.iter().any(|t| t.trim_end().ends_with('…')), "the overflow is marked\n{}", snapshot(&rows));
}

/// A title made only of zero-width characters (bidi marks here) is as
/// empty as `""` would be — it must fall back to the class, like `describe` already does
/// for a truly empty title.
#[test]
fn a_title_made_only_of_zero_width_characters_falls_back_to_the_class() {
    let mut w = windows();
    w[0].title = "\u{200e}\u{200f}\u{2066}\u{2069}".into();
    let mut l = Launcher::for_apps(LauncherConfig::default(), w, History::empty(200), NOW);
    l.set_catalog(catalog());
    let (b, rows) = draw(&mut l, 100);
    let row = &rows.rows[usize::from(b.list_top) - 1];
    assert!(row.text().contains("Alacritty"), "falls back to the class: {:?}", row.text());
}

#[test]
fn commands_mode_preview_shows_the_full_path_when_known() {
    let dir = crate::launcher::testing::TempDir::new("view-command-path");
    std::fs::write(dir.join("btop"), b"").unwrap();
    let mut l = launcher();
    l.path_dirs = vec![dir.to_path_buf()];
    typed(&mut l, ">top");
    let (_, rows) = draw(&mut l, 100);
    let text = snapshot(&rows);
    let expected = dir.join("btop").display().to_string();
    assert!(!text.contains("command on $PATH"), "a real path was resolved\n{text}");
    // The panel is only ~34 cells wide: a long $TMPDIR path is truncated, but its
    // prefix (well under that width) must still appear verbatim.
    assert!(text.contains(&expected[..20.min(expected.len())]), "{text}\nexpected a prefix of {expected:?}");
}

#[test]
fn an_empty_copy_leaves_the_actions_out_of_the_preview_and_the_help() {
    let config = LauncherConfig { copy: vec![], ..LauncherConfig::default() };
    let mut l = Launcher::for_apps(config.clone(), windows(), History::empty(200), NOW);
    typed(&mut l, "2+2");
    let (b, rows) = draw(&mut l, 100);
    let lines = panel(&rows, &b);
    assert!(lines.iter().all(|t| !t.contains("copy")), "{lines:?}");
    let mut c = Launcher::for_calc(config);
    typed(&mut c, "2+2");
    assert_eq!(help_text(&c), "esc close");
}

#[test]
fn the_prefix_in_all_fills_the_panel_with_the_whole_preview() {
    let mut l = launcher();
    l.clipboard = true;
    l.set_clips(vec![clip_row(1, "alpha beta gamma delta", "alpha", 3, false)]);
    typed(&mut l, "\"");
    let (b, rows) = draw(&mut l, 120);
    assert!(b.preview_columns > 0);
    let lines: Vec<String> = panel(&rows, &b).iter().map(|t| t.trim().to_string()).collect();
    assert!(lines.iter().any(|t| t.contains("alpha beta gamma delta")), "{lines:?}");
    assert!(lines.iter().any(|t| t == "enter  copy") && lines.iter().any(|t| t == "ctrl+enter  pin"), "{lines:?}");
    // The Clear row's panel says what it does.
    l.selected = 1;
    let (b, rows) = draw(&mut l, 120);
    assert!(panel(&rows, &b).iter().any(|t| t.contains("enter  clear")), "{:?}", panel(&rows, &b));
}
