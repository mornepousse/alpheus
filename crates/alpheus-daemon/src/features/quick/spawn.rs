//! How the quick panel starts a command: never waiting, one log line of fixed words.
//!
//! The Wi-Fi password goes on a standard input only.
//!
//! Never: put the Wi-Fi password in a command's arguments or format it with `Debug`, or name a program
//!   in a log line.
//! See: docs/features/quick-settings.md

use crate::features::quick::wifi::starts_attempt;
use crate::shell::popup::popup_body::PopupBody;
use crate::wayland::App;
use alpheus_base::log::write as log;
use alpheus_common::exec::argv::Argv;
use alpheus_common::exec::error::ExecError;
use alpheus_common::exec::executor::Executor;
use alpheus_common::exec::scope;
use alpheus_common::paths;
use alpheus_quick::panel::quick::Quick;
use std::path::{Path, PathBuf};

/// How the panel starts a command: bare, or in its own scope under systemd.
#[derive(Clone, Copy)]
pub(crate) enum How {
    Bare,
    /// The panel's `RunAndClose`: a session row (a locker lives as long as the lock and must outlive
    /// a restart of the daemon) or a `More...` tool.
    Scoped,
}

/// Starts `argv` for the open panel, never waiting, and logs the line `spawn_logged` or
/// `spawn_logged_scoped` returns.
pub(crate) fn start(app: &mut App, how: How, argv: &[String], what: &str) {
    let App { popup, exec, .. } = app;
    let q = match popup.body_mut() {
        Some(PopupBody::Quick(q)) => Some(q.as_mut()),
        _ => None,
    };
    let line = match how {
        How::Bare => spawn_logged(exec.as_ref(), q, argv, what),
        How::Scoped => {
            let path_dirs = alpheus_common::exec::path_dirs::path_dirs(|k| std::env::var_os(k));
            spawn_logged_scoped(exec.as_ref(), &paths::runtime_dir(), &path_dirs, q, argv, what)
        }
    };
    if let Some(line) = line {
        log(&line);
    }
}

/// Spawns `argv` for the open panel `q` (None: none open), never waiting: the log line,
/// `"quick: <what>"`, or `"quick: <what> could not start (<kind word>)"` once per program per open
/// (its row stays), the program itself never named. A
/// connection whose nmcli never started (NotFound) ends its attempt at once: nothing to follow.
pub(crate) fn spawn_logged(exec: &dyn Executor, q: Option<&mut Quick>, argv: &[String], what: &str) -> Option<String> {
    let program = argv.first()?;
    // The panel's one way out: its lines are built at run time (a UUID, a device) beside the
    // config's own commands, so they are checked here.
    let started = Argv::new(argv.to_vec()).map_err(ExecError::from).and_then(|argv| exec.spawn_argv(&argv));
    log_spawn(started, q, program, what)
}

/// The line of one spawn's `result`: see `spawn_logged`.
pub(crate) fn log_spawn(result: Result<(), ExecError>, q: Option<&mut Quick>, program: &str, what: &str) -> Option<String> {
    match result {
        Ok(()) => Some(format!("quick: {what}")),
        Err(e) => {
            let first = match q {
                Some(q) => {
                    if e == ExecError::NotFound && starts_attempt(what) {
                        q.wifi.never_started();
                    }
                    if e == ExecError::NotFound && what == "vpn up" {
                        q.vpn.never_started();
                    }
                    q.note_failure(program)
                }
                None => true,
            };
            first.then(|| format!("quick: {what} could not start ({})", alpheus_base::log::exec_word(&e)))
        }
    }
}

/// Spawns `argv` with the open password field's bytes and a newline on its standard input, never as an argument; the field closes right after, its buffer wiped,
/// whatever happened. The log line: `"quick: <what>"`, never the password, never the SSID. nmcli
/// not found ends the attempt at once; any other error may come after it started (it closed its
/// input early): the attempt stays, never retried, and ends by NetworkManager's word or its timeout.
pub(crate) fn quick_spawn_secret(exec: &dyn Executor, q: &mut Quick, argv: &[String], what: &str) -> Option<String> {
    let started = match (argv.split_first(), q.wifi.password()) {
        (Some((program, args)), Some(secret)) => {
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            Some((program.clone(), exec.spawn_with_input(program, &args, &[secret.bytes(), b"\n"])))
        }
        _ => None,
    };
    q.wifi.password_sent();
    match started {
        Some((_, Ok(()))) => Some(format!("quick: {what}")),
        Some((program, Err(e))) => {
            if e == ExecError::NotFound {
                q.wifi.never_started();
            }
            q.note_failure(&program)
                .then(|| format!("quick: {what} could not start or take its input ({})", alpheus_base::log::exec_word(&e)))
        }
        None => None,
    }
}

/// `spawn_logged` for a command a session row starts: in its own scope under systemd
/// (`scope::spawn_scoped`), so a restart of the daemon does not take it down.
pub(crate) fn spawn_logged_scoped(
    exec: &dyn Executor,
    runtime_dir: &Path,
    path_dirs: &[PathBuf],
    q: Option<&mut Quick>,
    argv: &[String],
    what: &str,
) -> Option<String> {
    let program = argv.first()?;
    // Checked here, as `spawn_logged`'s lines are.
    let argv = Argv::new(argv.to_vec()).map_err(ExecError::from);
    log_spawn(argv.and_then(|argv| scope::spawn_scoped(exec, runtime_dir, path_dirs, &argv)), q, program, what)
}
