//! The pinentry gpg-agent starts (`pinentry-program`): Assuan on stdio, the card on screen.
//!
//! The card is on the compositor `WAYLAND_DISPLAY` names, exit 0 when gpg-agent says `BYE` or closes the pipe.
//!
//! Never:
//! - print anything but `log`'s fixed words on stderr: stdout is gpg-agent's.
//!
//! See: docs/features/keyring-prompt.md.

fn main() {
    alpheus_pinentry::log::install_panic_hook();
    // Before any line is read: no core file and no /proc reading of what will be typed.
    alpheus_card::harden::harden();
    // SAFETY: no other thread runs yet; cosmic-text parses fonts with rayon, one thread is enough.
    unsafe { std::env::set_var("RAYON_NUM_THREADS", "1") };
    std::process::exit(alpheus_pinentry::card::pinentry::app::run())
}
