use super::*;
use alpheus_center::app::action::Tab;
use alpheus_center::diagnostics::query::Preset;
use alpheus_common::config::terminals::Terminals;
use alpheus_common::launcher_ipc::{CenterAsk, CenterThen, Reply};

fn args(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

fn cli(a: &[&str]) -> Cli {
    parse_cli(&args(a)).unwrap()
}

#[test]
fn a_tty_runs_the_terminal_even_with_a_wayland_display() {
    // `choose` never reads the environment: a WAYLAND_DISPLAY inherited over SSH cannot matter.
    // SAFETY: no other test of this crate reads or writes WAYLAND_DISPLAY.
    unsafe { std::env::set_var("WAYLAND_DISPLAY", "wayland-test") };
    let (with_tty, without) = (choose(true, &cli(&[])), choose(false, &cli(&[])));
    // SAFETY: as above. Removed before the asserts, so a failing one leaves no variable behind.
    unsafe { std::env::remove_var("WAYLAND_DISPLAY") };
    assert_eq!(with_tty, Mode::Terminal);
    assert_eq!(without, Mode::Ask);
}

#[test]
fn no_tty_asks_the_daemon() {
    assert_eq!(choose(false, &cli(&[])), Mode::Ask);
    assert_eq!(choose(false, &cli(&["--tab", "sound"])), Mode::Ask);
}

#[test]
fn terminal_flag_or_tty_runs_here() {
    assert_eq!(choose(true, &cli(&[])), Mode::Terminal);
    assert_eq!(choose(false, &cli(&["--terminal"])), Mode::Terminal);
}

#[test]
fn ask_of_maps_tab_preset_and_tool() {
    let ask = |a: &[&str]| ask_of(&cli(a).options);
    assert_eq!(ask(&[]), CenterAsk { tab: None, then: None });
    assert_eq!(ask(&["--tab", "sound"]), CenterAsk { tab: Some("sound".into()), then: None });
    assert_eq!(
        ask(&["--tab", "network", "--tool", "network"]),
        CenterAsk { tab: Some("network".into()), then: Some(CenterThen::Tool("network".into())) }
    );
    assert_eq!(ask(&["--tool", "mixer"]), CenterAsk { tab: None, then: Some(CenterThen::Tool("mixer".into())) });
    assert_eq!(
        ask(&["--tab", "diag", "--preset", "usb"]),
        CenterAsk { tab: Some("diagnostics".into()), then: Some(CenterThen::Preset("usb".into())) }
    );
    // The managed token is the daemon's business, never asked for.
    assert_eq!(ask(&["--managed", "1-2"]), CenterAsk::default());
}

#[test]
fn no_daemon_starts_the_terminal_itself() {
    let argv = alone_argv(&Terminals::default(), &args(&["--tab", "sound"]));
    assert_eq!(argv, ["foot", "--app-id=alpheus", "-e", "alpheus", "--terminal", "--tab", "sound"]);
}

#[test]
fn the_answers_to_the_ask() {
    let err = |k| Err(io::Error::from(k));
    assert_eq!(outcome(Ok(Reply::Done)), Outcome::Done);
    // No daemon, or one that does not know the verb: the terminal starts itself.
    assert_eq!(outcome(err(io::ErrorKind::NotFound)), Outcome::Alone);
    assert_eq!(outcome(err(io::ErrorKind::ConnectionRefused)), Outcome::Alone);
    assert_eq!(outcome(Ok(Reply::Error("unknown request".into()))), Outcome::Alone);
    // A daemon that did not answer may have opened it: no second window.
    assert_eq!(outcome(err(io::ErrorKind::TimedOut)), Outcome::Failed);
    assert_eq!(outcome(Ok(Reply::Busy)), Outcome::Failed);
}

#[test]
fn terminal_flag_forces_the_terminal_without_a_tty() {
    let c = cli(&["--terminal"]);
    assert!(c.terminal);
    assert_eq!(choose(false, &c), Mode::Terminal);
}

#[test]
fn terminal_flag_mixes_with_tab_and_preset() {
    let c = cli(&["--tab", "diagnostics", "--terminal", "--preset", "usb"]);
    assert!(c.terminal);
    assert_eq!(c.options.tab, Tab::Diagnostics);
    assert_eq!(c.options.preset, Some(Preset::Usb));
}

#[test]
fn the_bars_tab_names_are_all_accepted() {
    for (name, tab) in [
        ("sound", Tab::Sound),
        ("network", Tab::Network),
        ("bluetooth", Tab::Bluetooth),
        ("home", Tab::Home),
        ("diagnostics", Tab::Diagnostics),
    ] {
        assert_eq!(cli(&["--tab", name]).options.tab, tab, "{name}");
    }
}

#[test]
fn an_unknown_option_names_terminal_in_the_usage() {
    let e = parse_cli(&args(&["--bogus"])).unwrap_err();
    assert!(e.contains("--terminal"), "{e}");
    assert!(e.contains("--tab"), "{e}");
}
