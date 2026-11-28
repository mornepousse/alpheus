//! Which version of the control center runs: the terminal one, or the layer-shell surface.
//!
//! Never:
//! - read the environment: a `WAYLAND_DISPLAY` inherited over SSH must not turn a terminal into a
//!   surface, so the choice is the TTY and the flag, nothing else.
//!
//! The surface is another program, `alpheus-surface`, which `alpheus` execs: the terminal version
//! carries none of its code (owner's decision, 2026-11-28).
//!
//! See: docs/cli.md (the TTY rule).

use alpheus_center::app::run::{Options, parse_options};
use std::path::{Path, PathBuf};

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

/// The surface program: `alpheus-surface`, installed next to `alpheus` (the `PATH` is not searched).
pub fn surface_path(current_exe: &Path) -> PathBuf {
    current_exe.with_file_name("alpheus-surface")
}

/// What to do when the surface could not be started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fallback {
    Terminal,
    Message,
}

/// The terminal version where there is a terminal; a fixed message and exit 1 elsewhere.
pub fn after_failed_exec(tty: bool) -> Fallback {
    if tty { Fallback::Terminal } else { Fallback::Message }
}

#[cfg(test)]
mod tests;
