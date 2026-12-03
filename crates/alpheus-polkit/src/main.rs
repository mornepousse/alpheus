//! The resident's program: the exit status says why it ended (0 asked to stop, 1 restart me,
//! 3 not here).
//!
//! Never:
//! - print anything but `log`'s fixed words.
//!
//! See: docs/superpowers/specs/2026-12-03-polkit-agent-design.md.

fn main() {
    std::process::exit(alpheus_polkit::run::run(std::env::args_os().skip(1)))
}
