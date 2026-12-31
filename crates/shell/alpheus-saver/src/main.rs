//! `alpheus-saver` binary entry point.
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr))]

fn main() {
    alpheus_saver::log::install_panic_hook();
    std::process::exit(alpheus_saver::run(std::env::args_os().skip(1)));
}
