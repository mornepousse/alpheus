//! Whether the process runs in a terminal: what `alpheus` uses to choose between its own screen
//! and the daemon's managed window.
//!
//! Never:
//! - read the environment: the TTY and the controlling terminal are the rule (docs/cli.md).

/// A terminal is here when standard input and output are TTYs and the process has a controlling
/// terminal. The second condition tells a terminal from a compositor started on a VT, whose
/// bound children inherit the VT as stdio but, on compositors that run binds in a new session
/// (sway, Mango, Hyprland), have none.
pub fn is_terminal(stdio_tty: bool, controlling_tty: bool) -> bool {
    stdio_tty && controlling_tty
}

/// The probes of [`is_terminal`] on this process.
pub fn has_terminal() -> bool {
    // SAFETY: isatty(3) only reads the descriptor's kind.
    let stdio = unsafe { libc::isatty(0) == 1 && libc::isatty(1) == 1 };
    is_terminal(stdio, has_controlling_terminal())
}

/// `/dev/tty` opens only for a process with a controlling terminal (ENXIO otherwise).
fn has_controlling_terminal() -> bool {
    // SAFETY: a NUL-terminated path; the descriptor is closed at once.
    unsafe {
        let fd = libc::open(c"/dev/tty".as_ptr(), libc::O_RDWR | libc::O_NOCTTY | libc::O_NONBLOCK | libc::O_CLOEXEC);
        if fd < 0 {
            return false;
        }
        libc::close(fd);
        true
    }
}

#[cfg(test)]
mod tests;
