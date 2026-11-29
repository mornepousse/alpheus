//! The `alpheus` program: reads the command line (`alpheus [--terminal] [--tab <name>] [--preset
//! <slug>]`), runs the terminal control center, or execs `alpheus-surface` when it has no TTY. A
//! bad option prints a message and exits with code 2; everything else is in the library
//! (`app::run`, `mode`).
//!
//! Never:
//! - do anything else: a bad option is a message and exit code 2, and everything that could fail
//!   lives in the library so the tests can reach it.
//!
//! See: docs/cli.md (the options and the exit codes), docs/features/control-center.md.

use alpheus::mode::{Mode, choose, parse_cli, surface_path};
use alpheus_common::fallback::{Fallback, has_terminal, on_failure};
use std::os::unix::process::CommandExt;

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match parse_cli(&args) {
        Ok(cli) => match choose(has_terminal(), &cli) {
            Mode::Terminal => alpheus::app::run::run(cli.options),
            Mode::Surface => surface(&cli, &args),
        },
        Err(m) => {
            eprintln!("alpheus: {m}");
            std::process::exit(2);
        }
    }
}

/// Replace this process by `alpheus-surface` (same PID, same process group), the arguments passed
/// through. Only a failed exec returns here.
fn surface(cli: &alpheus::mode::Cli, args: &[String]) -> std::io::Result<()> {
    let Ok(me) = std::env::current_exe() else { return unavailable(cli) };
    let _ = std::process::Command::new(surface_path(&me)).args(args).exec();
    unavailable(cli)
}

fn unavailable(cli: &alpheus::mode::Cli) -> std::io::Result<()> {
    match on_failure(has_terminal()) {
        Fallback::Terminal => alpheus::app::run::run(cli.options),
        Fallback::Message => {
            // Fixed words: neither a path nor the system's text.
            eprintln!("alpheus: the control center surface is not available");
            std::process::exit(1);
        }
    }
}
