//! The pinentry gpg-agent starts (`pinentry-program`): Assuan on stdin and stdout, the card on the
//! compositor `WAYLAND_DISPLAY` names, exit 0 when gpg-agent says `BYE` or closes the pipe.
//!
//! Never:
//! - print anything but `log`'s fixed words on stderr: stdout is gpg-agent's.
//!
//! See: docs/superpowers/specs/2026-12-05-keyring-prompt-design.md, "alpheus-pinentry".

fn main() {
    alpheus_pinentry::log::install_panic_hook();
    // Before any line is read: no core file and no /proc reading of what will be typed.
    alpheus_card::harden::harden();
    // SAFETY: no other thread runs yet; cosmic-text parses fonts with rayon, one thread is enough.
    unsafe { std::env::set_var("RAYON_NUM_THREADS", "1") };
    std::process::exit(alpheus_pinentry::app::run())
}
