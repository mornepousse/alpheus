//! The resident's program: the exit status says why it ended (0 asked to stop, 1 restart me,
//! 3 not here).
//!
//! Never:
//! - print anything but `log`'s fixed words.
//!
//! See: docs/features/polkit.md.

fn main() {
    alpheus_polkit::log::install_panic_hook();
    std::process::exit(alpheus_polkit::process::resident::run(std::env::args_os().skip(1)))
}
