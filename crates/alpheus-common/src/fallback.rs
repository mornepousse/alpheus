//! What the control center does when the surface cannot start: the terminal version where there is
//! a terminal, a fixed message elsewhere. One copy, for `alpheus` and `alpheus-surface`.
//!
//! Never:
//! - read the environment: the TTY is the rule (docs/cli.md).

/// What to do when the surface could not be started or opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fallback {
    Terminal,
    Message,
}

/// The terminal version where there is a terminal; a fixed message and exit 1 elsewhere.
pub fn on_failure(tty: bool) -> Fallback {
    if tty { Fallback::Terminal } else { Fallback::Message }
}

/// Standard input and output are both terminals.
pub fn stdio_is_tty() -> bool {
    // SAFETY: isatty(3) only reads the descriptor's kind.
    unsafe { libc::isatty(0) == 1 && libc::isatty(1) == 1 }
}

#[cfg(test)]
mod tests;
