use super::*;
use alpheus_center::app::action::Tab;
use alpheus_center::diagnostics::query::Preset;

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
    assert_eq!(without, Mode::Surface);
}

#[test]
fn no_tty_opens_the_surface() {
    assert_eq!(choose(false, &cli(&[])), Mode::Surface);
    assert_eq!(choose(false, &cli(&["--tab", "sound"])), Mode::Surface);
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

#[test]
fn the_surface_is_the_program_next_to_this_one() {
    // Never a search of PATH: the neighbour of the running binary.
    assert_eq!(surface_path(Path::new("/nix/store/x-alpheus/bin/alpheus")), Path::new("/nix/store/x-alpheus/bin/alpheus-surface"));
    assert_eq!(surface_path(Path::new("alpheus")), Path::new("alpheus-surface"));
}
