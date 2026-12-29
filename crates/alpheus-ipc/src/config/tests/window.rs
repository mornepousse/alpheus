//! Tests of the managed window's command line.

use crate::config::terminals::window::*;
use alpheus_common::exec::argv::Argv;
use alpheus_common::theme::rgb::Rgb;

fn v(a: &[&str]) -> Argv {
    Argv::new(a.iter().map(|s| s.to_string()).collect()).unwrap()
}

fn colors() -> TermColors {
    TermColors { background: Rgb(0x1e, 0x1e, 0x2e), foreground: Rgb(0xcd, 0xd6, 0xf4), selection: Rgb(0x45, 0x47, 0x5a) }
}

#[test]
fn foot_gets_app_id_and_colors() {
    assert_eq!(
        window_argv(&v(&["foot", "-e"]), Some(&colors()), &v(&["alpheus", "--managed", "7-1"])),
        v(&[
            "foot",
            "--app-id=alpheus",
            "-o",
            "colors-dark.background=1e1e2e",
            "-o",
            "colors-dark.foreground=cdd6f4",
            "-o",
            "colors-dark.selection-background=45475a",
            "-e",
            "alpheus",
            "--managed",
            "7-1"
        ])
    );
    assert_eq!(window_argv(&v(&["foot", "-e"]), None, &v(&["x"])), v(&["foot", "--app-id=alpheus", "-e", "x"]), "no colours asked");
}

#[test]
fn kitty_and_alacritty_get_their_class() {
    for t in ["kitty", "alacritty"] {
        assert_eq!(window_argv(&v(&[t, "-e"]), Some(&colors()), &v(&["x"])), v(&[t, "--class", "alpheus", "-e", "x"]), "{t}");
    }
}

#[test]
fn the_program_is_known_by_its_file_name() {
    assert_eq!(window_argv(&v(&["/usr/bin/foot", "-e"]), None, &v(&["x"])), v(&["/usr/bin/foot", "--app-id=alpheus", "-e", "x"]));
}

#[test]
fn an_unknown_terminal_is_left_as_is() {
    let c = colors();
    assert_eq!(
        window_argv(&v(&["wezterm", "start", "--"]), Some(&c), &v(&["alpheus", "--managed", "7-1"])),
        v(&["wezterm", "start", "--", "alpheus", "--managed", "7-1"])
    );
    assert_eq!(window_argv(&v(&["footclient", "-e"]), Some(&c), &v(&["x"])), v(&["footclient", "-e", "x"]), "footclient shares a process");
}
