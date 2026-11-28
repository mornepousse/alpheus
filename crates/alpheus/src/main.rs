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

use alpheus::instance::{Claim, claim, dir, request_for};
use alpheus::mode::{Cli, Mode, choose, parse_cli, stdio_is_tty};
use alpheus::surface::run::run_surface;

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match parse_cli(&args) {
        Ok(cli) => match choose(stdio_is_tty(), &cli) {
            Mode::Terminal => alpheus::app::run::run(cli.options),
            Mode::Surface => surface(cli, &args),
        },
        Err(m) => {
            eprintln!("alpheus: {m}");
            std::process::exit(2);
        }
    }
}

/// The surface: the one instance runs it, a second start hands its request to the first and ends.
fn surface(cli: Cli, args: &[String]) -> std::io::Result<()> {
    let tab_given = args.iter().any(|a| a == "--tab" || a.starts_with("--tab="));
    match claim(&dir(), &request_for(&cli, tab_given)) {
        Ok(Claim::First(owner)) => run_surface(cli, owner),
        Ok(Claim::Sent) => Ok(()),
        Err(e) => {
            // Fixed words: neither a path nor the system's text.
            let why = if e.kind() == std::io::ErrorKind::TimedOut { "the running control center did not answer" } else { "cannot start" };
            eprintln!("alpheus: {why}");
            std::process::exit(1);
        }
    }
}
