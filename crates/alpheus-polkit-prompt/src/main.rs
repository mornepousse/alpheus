//! The prompt's program: the request on stdin, the exit status says how it went (0 authenticated,
//! 1 cancelled, 2 failed).
//!
//! Never:
//! - print anything but `log`'s fixed words: a request's text must not reach a log.
//!
//! See: docs/superpowers/specs/2026-12-03-polkit-agent-design.md.

use alpheus_polkit_prompt::app::{EXIT_FAILED, read_request, run};
use alpheus_polkit_prompt::log::log;

fn main() {
    alpheus_polkit_prompt::log::install_panic_hook();
    // Before the request (the cookie) and the password come in: no core dump, and the user's other
    // processes may not ptrace it or read its memory through /proc.
    alpheus_card::harden::harden();
    // SAFETY: no other thread runs yet; cosmic-text parses fonts with rayon, one thread is enough.
    unsafe { std::env::set_var("RAYON_NUM_THREADS", "1") };
    let code = match read_request(&mut std::io::stdin().lock()) {
        Some(request) => run(request),
        None => {
            log("bad request");
            EXIT_FAILED
        }
    };
    std::process::exit(code)
}
