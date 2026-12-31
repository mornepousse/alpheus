//! `alpheus-saver` binary entry point.

fn main() {
    alpheus_saver::log::install_panic_hook();
    std::process::exit(alpheus_saver::run(std::env::args_os().skip(1)));
}
