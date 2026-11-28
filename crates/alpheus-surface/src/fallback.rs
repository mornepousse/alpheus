//! What the surface does when it cannot open (no Wayland display, no layer shell, a compositor
//! that went away): the terminal version where there is a terminal, a fixed message elsewhere.
//!
//! Never:
//! - read the environment: the TTY is the rule, as for `alpheus` (docs/cli.md).

/// What to do after a failure to open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fallback {
    Terminal,
    Message,
}

/// The terminal version when standard input and output are terminals, a message otherwise.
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
