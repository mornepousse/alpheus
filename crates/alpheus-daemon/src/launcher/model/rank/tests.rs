//! Ranking's tests: the calculator, search, emoji and shell rows of a typed query.

use super::super::tests::{NOW, activate, app, catalog, launcher, sources, typed, windows};
use super::*;
use crate::launcher::calc::Answer;

fn with_calculator_app() -> Launcher {
    let mut l = Launcher::for_apps(LauncherConfig::default(), vec![], History::empty(200), NOW);
    l.set_catalog(Catalog { apps: vec![app("calc.desktop", "Calculator 2+2", &[])], commands: vec![] });
    l
}

#[test]
fn a_math_query_puts_the_calculator_first() {
    let mut l = with_calculator_app();
    typed(&mut l, "2+2");
    assert_eq!(l.results[0].source, Source::Calc);
    assert_eq!(l.calc, Some(Ok(Answer { text: "4".into(), bases: None })));
    assert!(l.results.iter().any(|h| h.source == Source::App(0)), "the app is still listed after it: {:?}", sources(&l));
    assert_eq!(l.selected, 0);
}

#[test]
fn a_plain_word_or_number_shows_no_calculator_row() {
    for query in ["firefox", "2048", "e", "7zip", "Steam 2", "Doom 2", "gimp-2.10", "x264", "-5"] {
        let mut l = launcher();
        typed(&mut l, query);
        assert!(!sources(&l).contains(&Source::Calc), "{query}: {:?}", sources(&l));
        assert_eq!(l.calc, None, "{query}");
    }
}

#[test]
fn enter_on_the_calculator_row_copies_the_result() {
    let mut l = launcher();
    typed(&mut l, "2+2");
    assert_eq!(l.key(Key::Enter), activate(Activation::Copy { text: "4".into() }));
}

#[test]
fn ctrl_enter_copies_the_expression_and_the_result() {
    let mut l = launcher();
    typed(&mut l, " 2+2 ");
    assert_eq!(l.key(Key::CtrlEnter), activate(Activation::Copy { text: "2+2 = 4".into() }));
}

#[test]
fn an_error_row_activates_nothing() {
    let mut l = launcher();
    typed(&mut l, "1/0");
    assert_eq!(l.results[0].source, Source::Calc);
    assert_eq!(l.key(Key::Enter), Outcome::Nothing);
    assert_eq!(l.key(Key::CtrlEnter), Outcome::Nothing);
}

#[test]
fn an_empty_copy_hides_the_action() {
    let config = LauncherConfig { copy: vec![], ..LauncherConfig::default() };
    let mut l = Launcher::for_apps(config, windows(), History::empty(200), NOW);
    l.set_catalog(catalog());
    typed(&mut l, "2+2");
    assert_eq!(l.results[0].source, Source::Calc);
    assert_eq!(l.key(Key::Enter), Outcome::Nothing);
    assert_eq!(l.key(Key::CtrlEnter), Outcome::Nothing);
}

#[test]
fn no_calculator_in_the_commands_mode() {
    let mut l = launcher();
    typed(&mut l, ">");
    assert_eq!(l.mode, Mode::Commands);
    typed(&mut l, "2+2");
    assert!(!sources(&l).contains(&Source::Calc));
    assert_eq!(l.calc, None);
}

#[test]
fn the_calculator_mode_shows_only_the_result() {
    let mut l = Launcher::for_calc(LauncherConfig::default());
    assert!(l.is_bare());
    assert!(l.results.is_empty());
    typed(&mut l, "pi");
    assert_eq!(l.results.len(), 1);
    assert_eq!(l.calc, Some(Ok(Answer { text: "3.14159265359".into(), bases: None })));
    l.set_catalog(catalog());
    assert_eq!(l.results.len(), 1);
    assert_eq!(l.key(Key::Tab), Outcome::Nothing);
    assert_eq!(l.key(Key::BackTab), Outcome::Nothing);
    assert_eq!(l.mode, Mode::Calc);
    assert_eq!(l.click_mode(Mode::Apps), Outcome::Nothing);
    assert_eq!(l.mode, Mode::Calc);
    // No prefix jump either.
    l.key(Key::CtrlU);
    typed(&mut l, ">");
    assert_eq!(l.mode, Mode::Calc);
    assert_eq!(l.key(Key::Enter), Outcome::Nothing, "'>' is no expression");
}

#[test]
fn the_calculator_mode_copies_on_enter() {
    let mut l = Launcher::for_calc(LauncherConfig::default());
    typed(&mut l, "2048");
    assert_eq!(l.key(Key::Enter), activate(Activation::Copy { text: "2048".into() }), "no looks_like_math filter in the mode");
}

#[test]
fn a_question_mark_shows_one_search_row() {
    let mut l = launcher();
    typed(&mut l, "? rust");
    assert!(matches!(l.results[..], [Hit { source: Source::Search, .. }]), "{:?}", l.results);
    assert_eq!(l.calc, None);
    let open = activate(Activation::Open { url: "https://duckduckgo.com/?q=rust".into() });
    assert_eq!(l.key(Key::Enter), open);
    assert_eq!(l.key(Key::CtrlEnter), open);
    assert_eq!(l.prefixed().map(|(_, t)| t), Some("rust"));
}

#[test]
fn a_bare_prefix_lists_nothing_and_enter_does_nothing() {
    for query in ["?", "? ", ":", "$"] {
        let mut l = launcher();
        typed(&mut l, query);
        assert!(l.results.is_empty(), "{query:?}: {:?}", l.results);
        assert_eq!(l.key(Key::Enter), Outcome::Nothing, "{query:?}");
        assert_eq!(l.key(Key::CtrlEnter), Outcome::Nothing, "{query:?}");
    }
}

#[test]
fn search_disabled_searches_the_text() {
    for config in [
        LauncherConfig { search: String::new(), ..LauncherConfig::default() },
        LauncherConfig { open: vec![], ..LauncherConfig::default() },
    ] {
        let mut l = Launcher::for_apps(config, windows(), History::empty(200), NOW);
        l.set_catalog(catalog());
        typed(&mut l, "?rust");
        assert!(!sources(&l).contains(&Source::Search), "{:?}", sources(&l));
        assert_eq!(l.prefixed(), None);
    }
}

#[test]
fn prefixes_only_in_all() {
    let mut l = launcher();
    l.key(Key::Tab);
    assert_eq!(l.mode, Mode::Apps);
    typed(&mut l, "? rust");
    assert!(!sources(&l).contains(&Source::Search));
    assert_eq!(l.prefixed(), None);
    let mut c = Launcher::for_calc(LauncherConfig::default());
    typed(&mut c, "? rust");
    assert!(!sources(&c).contains(&Source::Search));
    assert_eq!(c.prefixed(), None);
    let mut s = Launcher::for_script(LauncherConfig::default(), None, vec!["? rust".into()]);
    typed(&mut s, "? rust");
    assert_eq!(sources(&s), [Source::Line(0)], "still matches as a line");
    assert_eq!(s.prefixed(), None);
}

#[test]
fn a_prefix_hides_the_calculator() {
    let mut l = launcher();
    typed(&mut l, "? 2+2");
    assert_eq!(l.calc, None);
    assert_eq!(sources(&l), [Source::Search]);
    let mut l = launcher();
    typed(&mut l, "$ 2+2");
    assert_eq!(l.calc, None);
}

fn emoji_launcher(rows: u16) -> Launcher {
    let config = LauncherConfig { rows, ..LauncherConfig::default() };
    let mut l = Launcher::for_apps(config, windows(), History::empty(200), NOW);
    l.set_catalog(catalog());
    l
}

#[test]
fn a_colon_lists_emoji_and_copies() {
    let mut l = emoji_launcher(5);
    typed(&mut l, ":red heart");
    assert!(!l.results.is_empty() && l.results.len() <= 5, "{:?}", sources(&l));
    assert!(l.results.iter().all(|h| matches!(h.source, Source::Emoji(_))), "{:?}", sources(&l));
    let Source::Emoji(offset) = l.results[0].source else { unreachable!() };
    assert_eq!(emoji::at(offset).map(|(e, _)| e), Some("\u{2764}\u{fe0f}"));
    assert_eq!(l.key(Key::Enter), activate(Activation::Copy { text: "\u{2764}\u{fe0f}".into() }));
    assert_eq!(l.key(Key::CtrlEnter), activate(Activation::Copy { text: "red heart".into() }));
}

#[test]
fn a_zwj_emoji_copies_the_whole_sequence() {
    let mut l = emoji_launcher(5);
    typed(&mut l, ":family: man, woman, girl");
    assert_eq!(l.key(Key::Enter), activate(Activation::Copy { text: "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}".into() }));
}

#[test]
fn an_empty_copy_copies_no_emoji() {
    let config = LauncherConfig { copy: vec![], ..LauncherConfig::default() };
    let mut l = Launcher::for_apps(config, windows(), History::empty(200), NOW);
    typed(&mut l, ":heart");
    assert!(matches!(l.results[0].source, Source::Emoji(_)));
    assert_eq!(l.key(Key::Enter), Outcome::Nothing);
    assert_eq!(l.key(Key::CtrlEnter), Outcome::Nothing);
}

#[test]
fn a_bare_colon_lists_nothing() {
    let mut l = emoji_launcher(5);
    typed(&mut l, ":");
    assert!(l.results.is_empty());
    assert_eq!(l.key(Key::Enter), Outcome::Nothing);
}

#[test]
fn a_configured_mode_prefix_wins_over_a_query_prefix() {
    let config = LauncherConfig::from_text("[prefixes]\ncommands = \"$\"\n").unwrap();
    let mut l = Launcher::for_apps(config, windows(), History::empty(200), NOW);
    l.set_catalog(catalog());
    typed(&mut l, "$");
    assert_eq!((l.mode, l.query.as_str()), (Mode::Commands, ""), "the mode, not the shell prefix");
    assert_eq!(l.prefixed(), None);
    // Anything else typed first stays plain text for the `$` prefix.
    let mut l = launcher();
    typed(&mut l, "$");
    assert_eq!((l.mode, l.prefixed()), (Mode::All, Some((Prefix::Shell, ""))));
}

#[test]
fn a_password_dmenu_never_reads_a_prefix() {
    let flags = DmenuFlags { password: true, ..DmenuFlags::default() };
    let mut l = Launcher::for_dmenu(LauncherConfig::default(), None, vec![], flags);
    typed(&mut l, "? x");
    assert_eq!(l.query, "? x");
    assert_eq!(l.prefixed(), None);
    assert!(l.results.is_empty());
    let mut l = Launcher::for_dmenu(LauncherConfig::default(), None, vec![], flags);
    typed(&mut l, "$ x");
    assert_eq!(l.prefixed(), None);
    assert!(l.results.is_empty());
    assert!(!matches!(l.key(Key::Enter), Outcome::Activate(Activation::Shell { .. })), "a password prompt never runs `$`");
}

#[test]
fn a_dollar_shows_one_shell_row() {
    let mut l = launcher();
    typed(&mut l, "$ sleep 5 && notify-send hi");
    assert_eq!(sources(&l), [Source::Shell]);
    let text = "sleep 5 && notify-send hi".to_string();
    assert_eq!(l.key(Key::Enter), activate(Activation::Shell { text: text.clone(), terminal: false }));
    assert_eq!(l.key(Key::CtrlEnter), activate(Activation::Shell { text: text.clone(), terminal: true }));
    assert_eq!(l.click(0, false), activate(Activation::Shell { text: text.clone(), terminal: false }));
    assert_eq!(l.click(0, true), activate(Activation::Shell { text, terminal: true }));
    // Nothing after the prefix: no row, nothing to run.
    let mut l = launcher();
    typed(&mut l, "$ ");
    assert!(l.results.is_empty());
    assert_eq!(l.key(Key::Enter), Outcome::Nothing);
}

#[test]
fn a_configured_dollar_prefix_still_enters_commands() {
    let config = LauncherConfig::from_text("[prefixes]\ncommands = \"$\"\n").unwrap();
    let mut l = Launcher::for_apps(config, windows(), History::empty(200), NOW);
    l.set_catalog(catalog());
    typed(&mut l, "$");
    assert_eq!(l.mode, Mode::Commands);
    assert!(!l.results.iter().any(|h| h.source == Source::Shell));
}
