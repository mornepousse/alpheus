//! `Outcome`, what the daemon's answer leads to, and the terminal opened when no daemon answers.

use alpheus_common::config::terminals::window::window_argv;
use alpheus_common::config::terminals::{Terminals, launcher_terminals};
use alpheus_common::exec::argv::Argv;
use alpheus_common::launcher_ipc::reply::Reply;
use std::io;
use std::path::Path;

/// What to do with the daemon's answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The window is up (or was told): exit 0.
    Done,
    /// No daemon, or one that does not know the verb: open the terminal ourselves.
    Alone,
    /// Anything else: say so, exit 1.
    Failed,
}

pub fn outcome(r: io::Result<Reply>) -> Outcome {
    match r {
        Ok(Reply::Done) => Outcome::Done,
        // What a daemon without the verb answers (its decoder, or the launcher host before the
        // verb): an old daemon. Any other refusal is a real one and opens nothing a second time.
        Ok(Reply::Error(m)) if m == "malformed request: unknown request \"center\"" || m == "not a launcher request" => Outcome::Alone,
        Err(e) if matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused) => Outcome::Alone,
        _ => Outcome::Failed,
    }
}

/// `alone_argv` over the terminal of `launcher_toml`; the file's warning, a fixed sentence, is
/// handed to `warn`: no daemon is there to log it.
pub fn alone_command(launcher_toml: &Path, args: &[String], warn: &mut dyn FnMut(&str)) -> Vec<String> {
    let (terminals, warning) = launcher_terminals(launcher_toml);
    if let Some(w) = warning {
        warn(&w);
    }
    alone_argv(&terminals, args)
}

/// The user's terminal running `alpheus --terminal <args>`: no `--managed`, no colours (the daemon
/// owns the theme), so this window serves nothing.
pub fn alone_argv(t: &Terminals, args: &[String]) -> Vec<String> {
    let mut command = vec!["alpheus".to_string(), "--terminal".to_string()];
    // `--managed` names a live window's socket: a typed one never goes on to a new window.
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--managed" => {
                it.next();
            }
            a if a.starts_with("--managed=") => {}
            _ => command.push(a.clone()),
        }
    }
    // The words typed on this command line: checked here.
    match Argv::new(command.clone()) {
        Ok(command) => window_argv(&t.terminal, None, &command).as_slice().to_vec(),
        // No command to make of it: run as written, and the start says why it failed.
        Err(_) => t.terminal.as_slice().iter().cloned().chain(command).collect(),
    }
}
