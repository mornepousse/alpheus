//! The prompt's one log line: a fixed word on stderr.
//!
//! Never:
//! - take anything but a `&'static str`: a request, a user name, PAM text or a helper's path
//!   must not reach a log.
//!
//! See: docs/superpowers/specs/2026-12-03-polkit-agent-design.md.

use std::io::Write;

/// `alpheus-polkit-prompt: <word>` on stderr; a closed stderr is ignored.
pub fn log(word: &'static str) {
    let _ = writeln!(std::io::stderr(), "alpheus-polkit-prompt: {word}");
}

/// Replaces the default panic hook, which prints the panic's message to stderr (the journal): a
/// message can quote a request, a PAM line or a user name. This one prints the thread and the place
/// only, as the daemon's `install_panic_hook` does. Unwinding and exit statuses are unchanged.
pub fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let (file, line, column) = info.location().map_or(("<unknown>", 0, 0), |l| (l.file(), l.line(), l.column()));
        let thread = std::thread::current();
        let _ = writeln!(
            std::io::stderr(),
            "alpheus-polkit-prompt: thread '{}' panicked at {file}:{line}:{column} (message not logged)",
            thread.name().unwrap_or("<unnamed>")
        );
    }));
}
