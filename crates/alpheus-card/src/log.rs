//! The card programs' one log line: a fixed word on stderr, after the program's name.
//!
//! Never:
//! - take anything but a `&'static str`: a request, a user name, PAM text, a caller's description
//!   or a path must not reach a log.
//!
//! See: docs/superpowers/specs/2026-12-05-keyring-prompt-design.md.

use std::io::Write;
use std::sync::OnceLock;

static PROGRAM: OnceLock<&'static str> = OnceLock::new();

/// Names the program in every line; the first call wins. Called first thing in `main`.
pub fn set_program(name: &'static str) {
    let _ = PROGRAM.set(name);
}

fn program() -> &'static str {
    PROGRAM.get().copied().unwrap_or("alpheus-card")
}

/// `<program>: <word>` on stderr; a closed stderr is ignored.
pub fn log(word: &'static str) {
    log_to(&mut std::io::stderr(), word);
}

fn log_to(w: &mut impl Write, word: &'static str) {
    let _ = writeln!(w, "{}: {word}", program());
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
            "{}: thread '{}' panicked at {file}:{line}:{column} (message not logged)",
            program(),
            thread.name().unwrap_or("<unnamed>")
        );
    }));
}

#[cfg(test)]
mod tests;
