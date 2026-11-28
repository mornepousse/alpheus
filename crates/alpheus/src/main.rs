//! The `alpheus` program: reads the command line (`alpheus [--terminal] [--tab <name>] [--preset
//! <slug>]`) and runs the control center, in the terminal when standard input and output are one
//! (or `--terminal`), as a layer-shell surface otherwise. A bad option prints a message and exits
//! with code 2; everything else is in the library (`app::run`, `mode`).
//!
//! Never:
//! - do anything else: a bad option is a message and exit code 2, and everything that could fail
//!   lives in the library so the tests can reach it.
//!
//! See: docs/cli.md (the options and the exit codes), docs/features/control-center.md.

use alpheus::mode::{Mode, choose, parse_cli, stdio_is_tty};

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match parse_cli(&args) {
        Ok(cli) => match choose(stdio_is_tty(), &cli) {
            Mode::Terminal => alpheus::app::run::run(cli.options),
            // The surface arrives with its Wayland half; until then there is none.
            Mode::Surface => {
                eprintln!("alpheus: no Wayland layer-shell, run it from a terminal");
                std::process::exit(1);
            }
        },
        Err(m) => {
            eprintln!("alpheus: {m}");
            std::process::exit(2);
        }
    }
}
