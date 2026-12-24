//! What the `alpheus` program does: run the control center here (a terminal, or `--terminal`), or
//! ask the daemon for the window it manages (no terminal).
//!
//! Never:
//! - read the environment: a `WAYLAND_DISPLAY` inherited over SSH must not turn a terminal into a
//!   request, so the choice is the terminal probe and the flag, nothing else;
//! - open a second window for a daemon that did not answer: it may have opened one.
//!
//! See: docs/cli.md (the TTY rule), docs/features/control-center.md.

use alpheus_center::app::center::run::options::{Options, parse_options};
use alpheus_center::state::tab::Tab;
use alpheus_common::config::terminals::Terminals;
use alpheus_common::config::terminals::window::window_argv;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::verbs::center::CenterAsk;
use alpheus_common::launcher_ipc::verbs::center::then::CenterThen;
use std::io;

/// What runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// The control center, in this terminal.
    Terminal,
    /// No terminal: the daemon's managed window is asked for.
    Ask,
    /// `--managed` with no terminal under it: a typed token, refused; the daemon is never asked.
    Refused,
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

/// The terminal when asked for or when there is one (`alpheus_common::process::terminal::has_terminal`); the
/// daemon's window otherwise.
pub fn choose(tty: bool, cli: &Cli) -> Mode {
    if cli.terminal || tty {
        Mode::Terminal
    } else if cli.options.managed.is_some() {
        Mode::Refused
    } else {
        Mode::Ask
    }
}

/// Whether the command line names a tab (`--tab X` or `--tab=X`): a Home that was asked for is
/// not the Home of no option.
pub fn tab_given(args: &[String]) -> bool {
    args.iter().any(|a| a == "--tab" || a.starts_with("--tab="))
}

/// The request for the options: the tab when it was given, then the preset or the tool. The wire
/// has no `then` without a tab, so a tool brings its own and a preset the Diagnostics one.
/// `--managed` is the daemon's own token and is never asked for.
pub fn ask_of(o: &Options, tab_given: bool) -> CenterAsk {
    let (tab, then) = match (o.preset, o.tool) {
        (Some(p), _) => (Some(Tab::Diagnostics), Some(CenterThen::Preset(p.slug().to_string()))),
        (None, Some(t)) => (Some(t.tab()), Some(CenterThen::Tool(t.slug().to_string()))),
        (None, None) => (tab_given.then_some(o.tab), None),
    };
    // The page rides on the tab's name (`settings/notifications`): the wire has no field for it.
    let tab = tab.map(|t| match (t, o.page) {
        (Tab::Settings, Some(p)) => format!("{}/{}", t.slug(), p.slug()),
        _ => t.slug().to_string(),
    });
    CenterAsk { tab, then }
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
        // What a daemon without the verb answers (its decoder, or the launcher host before the
        // verb): an old daemon. Any other refusal is a real one and opens nothing a second time.
        Ok(Reply::Error(m)) if m == "malformed request: unknown request \"center\"" || m == "not a launcher request" => Outcome::Alone,
        Err(e) if matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused) => Outcome::Alone,
        _ => Outcome::Failed,
    }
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
    window_argv(&t.terminal, None, &command)
}

#[cfg(test)]
mod tests;
