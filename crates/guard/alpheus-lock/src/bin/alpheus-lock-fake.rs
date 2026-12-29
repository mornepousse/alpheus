//! The headless tests' locker: alpheus-lock with the fake authenticator (`fake::FAKE_PASSWORD`).
//! Built only with the `fake-auth` feature, never by the flake. `ALPHEUS_LOCK_FAKE_DUMPABLE` keeps
//! it dumpable so the memory tests can read its PSS (/proc/<pid>/smaps_rollup); nothing else differs.
//! Never run it by hand: it locks the session it is started in.

use alpheus_lock::Hardening;
use alpheus_lock::fake::Fake;

fn main() {
    alpheus_card::log::set_program("alpheus-lock");
    alpheus_card::log::install_panic_hook();
    let hardening = if std::env::var_os("ALPHEUS_LOCK_FAKE_DUMPABLE").is_some() { Hardening::KeepDumpable } else { Hardening::Full };
    std::process::exit(alpheus_lock::run(hardening, || Some(Fake)));
}
