//! The resident's one log line: a fixed word on stderr.
//!
//! Never:
//! - take anything but a `&'static str`: a request, a user name or a path must not reach a log.
//!
//! See: docs/superpowers/specs/2026-12-03-polkit-agent-design.md.

use std::io::Write;

/// `alpheus-polkit: <word>` on stderr; a closed stderr is ignored.
pub fn log(word: &'static str) {
    let _ = writeln!(std::io::stderr(), "alpheus-polkit: {word}");
}
