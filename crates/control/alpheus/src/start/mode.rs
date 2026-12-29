//! `Mode`, what runs: the terminal, the daemon's window, or a refusal.

use crate::start::cli::Cli;

/// What runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// The control center, in this terminal.
    Terminal,
    /// No terminal: the daemon's managed window is asked for.
    Ask,
    /// `--managed` with no terminal under it: a typed token, refused; the daemon is never asked.
    Refused,
}

/// The terminal when asked for or when there is one (`alpheus_common::process::terminal::has_terminal`); the
/// daemon's window otherwise.
pub fn choose(tty: bool, cli: &Cli) -> Mode {
    if cli.terminal || tty {
        Mode::Terminal
    } else if cli.options.managed.is_some() {
        Mode::Refused
    } else {
        Mode::Ask
    }
}
