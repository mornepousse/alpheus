//! The pinentry's one log line: a fixed word on stderr, written by `alpheus_card::log` under this
//! program's name.
//!
//! Never:
//! - take anything but a `&'static str`: a description, a title, a prompt or key info must not
//!   reach a log.
//!
//! See: docs/superpowers/specs/2026-12-05-keyring-prompt-design.md, "Common to both".

const PROGRAM: &str = "alpheus-pinentry";

/// `alpheus-pinentry: <word>` on stderr; a closed stderr is ignored.
pub fn log(word: &'static str) {
    alpheus_card::log::log(word);
}

/// Names the program in every line, then replaces the default panic hook with
/// `alpheus_card::log`'s, which prints the thread and the place and never the panic's message.
pub fn install_panic_hook() {
    alpheus_card::log::set_program(PROGRAM);
    alpheus_card::log::install_panic_hook();
}
