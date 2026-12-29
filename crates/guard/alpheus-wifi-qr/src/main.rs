//! The Wi-Fi QR program: `alpheus-wifi-qr [--uuid <uuid>]`.
//!
//! It shows the connected network's QR code on a card and exits 0 when it closes (2 when no card
//! can be shown, 2 on bad arguments).
//!
//! Never:
//! - print anything but `alpheus_card::log`'s fixed words: the network and its password must not
//!   reach a log.
//!
//! See: docs/features/network.md.

use alpheus_common::exec::system::SystemExecutor;
use alpheus_wifi_qr::card::qr::app;

fn main() {
    alpheus_card::log::set_program("alpheus-wifi-qr");
    alpheus_card::log::install_panic_hook();
    // Before the arguments are read and before nmcli's password comes in: no core dump, and the
    // user's other processes may not ptrace it or read its memory through /proc.
    alpheus_card::harden::harden();
    // SAFETY: no other thread runs yet; cosmic-text parses fonts with rayon, one thread is enough.
    unsafe { std::env::set_var("RAYON_NUM_THREADS", "1") };
    let Ok(uuid) = app::parse_args(std::env::args_os().skip(1)) else {
        alpheus_card::log::log("bad arguments");
        std::process::exit(2)
    };
    let exec = SystemExecutor::new(std::time::Duration::from_secs(10));
    std::process::exit(app::run(&exec, uuid))
}
