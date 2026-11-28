//! Which version of the control center runs: the terminal one, or the layer-shell surface.
//!
//! Never:
//! - read the environment: a `WAYLAND_DISPLAY` inherited over SSH must not turn a terminal into a
//!   surface, so the choice is the TTY and the flag, nothing else.
//!
//! See: docs/cli.md (the TTY rule).

use alpheus_center::app::run::{Options, parse_options};

/// The version that runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Terminal,
    Surface,
}

/// The command line: the options of the control center, and `--terminal`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cli {
    pub options: Options,
    pub terminal: bool,
}

/// `--terminal` is taken out; the rest goes to `parse_options` (which owns the usage text).
pub fn parse_cli(args: &[String]) -> Result<Cli, String> {
    let terminal = args.iter().any(|a| a == "--terminal");
    let rest: Vec<String> = args.iter().filter(|a| *a != "--terminal").cloned().collect();
    Ok(Cli { options: parse_options(&rest)?, terminal })
}

/// The terminal when asked for or when standard input and output are one; the surface otherwise.
pub fn choose(tty: bool, cli: &Cli) -> Mode {
    if cli.terminal || tty { Mode::Terminal } else { Mode::Surface }
}

/// Standard input and output are both terminals.
pub fn stdio_is_tty() -> bool {
    // SAFETY: isatty(3) only reads the descriptor's kind.
    unsafe { libc::isatty(0) == 1 && libc::isatty(1) == 1 }
}

#[cfg(test)]
mod tests;
