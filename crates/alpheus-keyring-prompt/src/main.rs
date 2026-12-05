//! gcr's system prompter, started by D-Bus (`org.gnome.keyring.SystemPrompter` and
//! `org.gnome.keyring.PrivatePrompter`): serves the session bus, shows the card on the compositor
//! `WAYLAND_DISPLAY` names, and exits a few seconds after the last prompt.
//!
//! See: docs/superpowers/specs/2026-12-05-keyring-prompt-design.md, "alpheus-keyring-prompt".

fn main() {
    alpheus_keyring_prompt::log::install_panic_hook();
    // Before the bus is read: no core file and no /proc reading of what will be typed.
    alpheus_card::harden::harden();
    // SAFETY: no other thread runs yet; cosmic-text parses fonts with rayon, one thread is enough.
    unsafe { std::env::set_var("RAYON_NUM_THREADS", "1") };
    std::process::exit(alpheus_keyring_prompt::app::run())
}
