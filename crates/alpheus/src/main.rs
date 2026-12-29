//! The `alpheus` program: reads the command line and starts the control center.
//! The line is `alpheus [--terminal] [--tab <name>] [--preset
//! <slug> | --tool <name>]`; it runs the terminal control center, or, without a TTY, asks the
//! daemon for its managed window (`center`). A bad option prints a message and exits with code 2;
//! everything else is in the library (`app::run`, `start`).
//!
//! Never:
//! - do anything else: a bad option is a message and exit code 2, and everything that could fail
//!   lives in the library so the tests can reach it.
//!
//! See: docs/cli.md (the options and the exit codes), docs/features/control-center.md.

use alpheus::start::ask::ask_of;
use alpheus::start::cli::{Cli, parse_cli, tab_given};
use alpheus::start::mode::{Mode, choose};
use alpheus::start::outcome::{Outcome, alone_argv, outcome};
use alpheus_common::config::terminals::launcher_terminals;
use alpheus_common::launcher_ipc::client::exchange;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::launcher_ipc::socket::socket_path;
use alpheus_common::paths::{config_dir, runtime_dir};
use alpheus_common::process::terminal::has_terminal;
use std::os::unix::process::CommandExt;
use std::time::Duration;

/// How long the daemon has to answer: it only starts a window or writes a line.
const ANSWER: Duration = Duration::from_secs(2);

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match parse_cli(&args) {
        Ok(cli) => match choose(has_terminal(), &cli) {
            Mode::Terminal => {
                // After `run`, the terminal is the user's again: the line stays on screen.
                if let Err(e) = alpheus::app::center::run::run(cli.options) {
                    eprintln!("alpheus: {e}");
                    std::process::exit(1);
                }
                Ok(())
            }
            Mode::Ask => ask(&cli, &args),
            Mode::Refused => {
                eprintln!("alpheus: --managed needs a terminal");
                std::process::exit(1);
            }
        },
        Err(m) => {
            eprintln!("alpheus: {m}");
            std::process::exit(2);
        }
    }
}

/// Asks the daemon for the window; without a daemon, opens the user's terminal on `alpheus
/// --terminal` itself (this process becomes it: same PID, same process group).
#[expect(clippy::unnecessary_wraps, reason = "an arm of `main`'s `io::Result`, as the terminal's run is")]
fn ask(cli: &Cli, args: &[String]) -> std::io::Result<()> {
    let request = Request::Center(ask_of(&cli.options, tab_given(args)));
    match outcome(exchange(&socket_path(&runtime_dir()), &request, ANSWER)) {
        Outcome::Done => Ok(()),
        Outcome::Alone => {
            let (terminals, _) = launcher_terminals(&config_dir().join("launcher.toml"));
            let argv = alone_argv(&terminals, args);
            // Only a failed exec returns. Fixed words: neither the program nor the system's text.
            let _ = std::process::Command::new(&argv[0]).args(&argv[1..]).exec();
            eprintln!("alpheus: no terminal to open the control center in");
            std::process::exit(1);
        }
        Outcome::Failed => {
            eprintln!("alpheus: the daemon did not open the control center");
            std::process::exit(1);
        }
    }
}
