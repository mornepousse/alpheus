//! The `alpheus-demon` binary: one call into `startup::run`, whose answer is the exit code.
//!
//! The answer can also be the daemon starting itself again after a change of the control
//! center's settings.
//!
//! See: docs/cli.md (the exit codes), docs/ARCHITECTURE.md ("Entry points").

#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr))]

use alpheus_daemon::startup::run::stop::exec_self;
use alpheus_daemon::startup::run::{Ending, run};

fn main() {
    // `exec_self` comes back only when it failed: its code.
    std::process::exit(match run() {
        Ending::Exit(code) => code,
        Ending::Restart => exec_self(),
    });
}
