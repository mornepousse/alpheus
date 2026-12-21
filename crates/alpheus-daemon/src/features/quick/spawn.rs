//! How the quick panel starts a command: never waiting, one log line of fixed words, the Wi-Fi
//! password on a standard input only.
//!
//! Never: put the Wi-Fi password in a command's arguments or format it with `Debug`, or name a program
//!   in a log line.
//! See: docs/features/quick-settings.md

use super::Quick;
use crate::features::wifi::starts_attempt;
use alpheus_common::exec::{ExecError, Executor};

/// Spawns `argv` for the open panel `q` (None: none open), never waiting: the log line,
/// `"quick: <what>"`, or `"quick: <what> could not start (<kind word>)"` once per program per open
/// (its row stays), the program itself never named. A
/// connection whose nmcli never started (NotFound) ends its attempt at once: nothing to follow.
pub(crate) fn spawn_logged(exec: &dyn Executor, q: Option<&mut Quick>, argv: &[String], what: &str) -> Option<String> {
    let (program, args) = argv.split_first()?;
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    log_spawn(exec.spawn(program, &args), q, program, what)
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
            first.then(|| format!("quick: {what} could not start ({})", crate::log::exec_word(&e)))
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
            q.note_failure(&program).then(|| format!("quick: {what} could not start or take its input ({})", crate::log::exec_word(&e)))
        }
        None => None,
    }
}
