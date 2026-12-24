use super::support::{args, cli};
use crate::start::cli::parse_cli;
use alpheus_center::diagnostics::query::preset::Preset;
use alpheus_center::state::tab::Tab;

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
        ("power", Tab::Power),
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
