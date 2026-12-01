//! What the `alpheus` program does: run the control center here (a terminal, or `--terminal`), or
//! ask the daemon for the window it manages (no terminal).
//!
//! Never:
//! - read the environment: a `WAYLAND_DISPLAY` inherited over SSH must not turn a terminal into a
//!   request, so the choice is the terminal probe and the flag, nothing else;
//! - open a second window for a daemon that did not answer: it may have opened one.
//!
//! See: docs/cli.md (the TTY rule), docs/features/control-center.md.

use alpheus_center::app::action::Tab;
use alpheus_center::app::run::{Options, parse_options};
use alpheus_common::config::terminals::{Terminals, window_argv};
use alpheus_common::launcher_ipc::{CenterAsk, CenterThen, Reply};
use std::io;

/// What runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// The control center, in this terminal.
    Terminal,
    /// No terminal: the daemon's managed window is asked for.
    Ask,
}

/// The command line: the options of the control center, and `--terminal`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cli {
    pub options: Options,
    pub terminal: bool,
}

/// `--terminal` is taken out; the rest goes to `parse_options` (which owns the usage text).
pub fn parse_cli(args: &[String]) -> Result<Cli, String> {
    let terminal = args.iter().any(|a| a == "--terminal");
    let rest: Vec<String> = args.iter().filter(|a| *a != "--terminal").cloned().collect();
    Ok(Cli { options: parse_options(&rest)?, terminal })
}

/// The terminal when asked for or when there is one (`alpheus_common::fallback::has_terminal`); the
/// daemon's window otherwise.
pub fn choose(tty: bool, cli: &Cli) -> Mode {
    if cli.terminal || tty { Mode::Terminal } else { Mode::Ask }
}

/// The request for the options: the tab unless it is Home (the daemon's own default), then the
/// preset or the tool. `--managed` is the daemon's own token and is never asked for.
pub fn ask_of(o: &Options) -> CenterAsk {
    let then = match (o.preset, o.tool) {
        (Some(p), _) => Some(CenterThen::Preset(p.slug().to_string())),
        (None, Some(t)) => Some(CenterThen::Tool(t.slug().to_string())),
        (None, None) => None,
    };
    CenterAsk { tab: (o.tab != Tab::Home).then(|| o.tab.slug().to_string()), then }
}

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
        Ok(Reply::Error(_)) => Outcome::Alone,
        Err(e) if matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused) => Outcome::Alone,
        _ => Outcome::Failed,
    }
}

/// The user's terminal running `alpheus --terminal <args>`: no `--managed`, no colours (the daemon
/// owns the theme), so this window serves nothing.
pub fn alone_argv(t: &Terminals, args: &[String]) -> Vec<String> {
    let mut command = vec!["alpheus".to_string(), "--terminal".to_string()];
    command.extend(args.iter().cloned());
    window_argv(&t.terminal, None, &command)
}

#[cfg(test)]
mod tests;
