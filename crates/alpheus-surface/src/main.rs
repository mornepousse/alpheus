//! The `alpheus-surface` program: the control center as a layer-shell box. `alpheus` execs it
//! when it has no TTY (`alpheus [--tab <name>] [--preset <slug>]`, the options passed through).
//! A bad option prints a message and exits with code 2.
//!
//! Never:
//! - do anything else: everything that could fail lives in the library so the tests can reach it.
//!
//! See: docs/cli.md (the two programs), docs/features/control-center.md.

use alpheus_center::app::run::parse_options;
use alpheus_common::fallback::{Fallback, has_terminal, on_failure};
use alpheus_surface::instance::{Claim, claim, dir, request_for};
use alpheus_surface::surface::run::run_surface;

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let options = match parse_options(&args) {
        Ok(o) => o,
        Err(m) => {
            eprintln!("alpheus-surface: {m}");
            std::process::exit(2);
        }
    };
    let tab_given = args.iter().any(|a| a == "--tab" || a.starts_with("--tab="));
    match claim(&dir(), &request_for(&options, tab_given)) {
        Ok(Claim::First(owner)) => match run_surface(options.clone(), owner) {
            Ok(()) => Ok(()),
            Err(_) => match on_failure(has_terminal()) {
                Fallback::Terminal => alpheus_center::app::run::run(options),
                Fallback::Message => {
                    eprintln!("alpheus-surface: cannot open the control center");
                    std::process::exit(1);
                }
            },
        },
        Ok(Claim::Sent) => Ok(()),
        Err(e) => {
            // Fixed words: neither a path nor the system's text.
            let why = if e.kind() == std::io::ErrorKind::TimedOut { "the running control center did not answer" } else { "cannot start" };
            eprintln!("alpheus-surface: {why}");
            std::process::exit(1);
        }
    }
}
