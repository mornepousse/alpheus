use super::support::cli;
use crate::start::mode::{Mode, choose};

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
fn managed_without_a_tty_is_refused_never_asked() {
    // `--managed` names a live window's socket: with no terminal under it, nothing is asked.
    assert_eq!(choose(false, &cli(&["--managed", "123-4"])), Mode::Refused);
    assert_eq!(choose(true, &cli(&["--managed", "123-4"])), Mode::Terminal);
}

#[test]
fn terminal_flag_or_tty_runs_here() {
    assert_eq!(choose(true, &cli(&[])), Mode::Terminal);
    assert_eq!(choose(false, &cli(&["--terminal"])), Mode::Terminal);
}

#[test]
fn terminal_flag_forces_the_terminal_without_a_tty() {
    let c = cli(&["--terminal"]);
    assert!(c.terminal);
    assert_eq!(choose(false, &c), Mode::Terminal);
}
