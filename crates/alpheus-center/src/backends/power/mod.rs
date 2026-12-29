//! Session power. Lock, log out, reboot and power off run the commands of bar.toml's `[quick]`
//! (`SessionCommands`, the same ones as the bar's power menu); `[]` hides its action.
//! They start detached, as the bar starts them. There is no Suspend: alpheus never handles sleep.
//!
//! Never:
//! - spell a session command out in code: they are the user's (`[quick]`), with neutral defaults;
//! - call the service behind the tool: the tool is the interface, and a missing one leaves the row
//!   or the tab empty rather than failing;
//! - run anything in a test: the fake executor answers (AGENTS.md).
//!
//! See: docs/features/control-center.md, docs/install.md (the tools), docs/decisions.md ("The
//! control center's session actions use bar.toml's `[quick]` commands").

pub mod perform;

use alpheus_common::backends::error::BackendError;
use alpheus_common::backends::power::action::PowerAction;
use alpheus_common::backends::power::session_commands::SessionCommands;
use alpheus_common::backends::result::{BResult, exec_error};
use alpheus_common::exec::argv::Argv;
use alpheus_common::exec::executor::Executor;
use alpheus_common::exec::scope;
use perform::Power;
use std::path::PathBuf;
use std::sync::Arc;

pub struct SessionPower {
    exec: Arc<dyn Executor>,
    commands: SessionCommands,
    /// $XDG_RUNTIME_DIR, where systemd's user manager is looked for (`scope::spawner`).
    runtime_dir: PathBuf,
    /// The directories of $PATH, where the program is looked up before it starts (`scope::spawn_scoped`).
    path_dirs: Vec<PathBuf>,
}

impl SessionPower {
    /// `runtime_dir` is $XDG_RUNTIME_DIR (tests: one that holds no systemd socket), `path_dirs` the
    /// directories of $PATH.
    pub fn new(exec: Arc<dyn Executor>, commands: SessionCommands, runtime_dir: PathBuf, path_dirs: Vec<PathBuf>) -> Self {
        SessionPower { exec, commands, runtime_dir, path_dirs }
    }

    /// `argv` started detached, in its own `systemd-run --user --scope` when systemd's user manager
    /// is reachable: the control center may run in the daemon's managed terminal, and a locker that
    /// lives as long as the lock must outlive a restart of the daemon's control group. A program
    /// not on $PATH is reported (`systemd-run` would start it detached and hide it).
    fn start(&self, argv: &Argv) -> BResult<()> {
        scope::spawn_scoped(&*self.exec, &self.runtime_dir, &self.path_dirs, argv).map_err(|e| exec_error(argv.program(), e))
    }
}

impl Power for SessionPower {
    fn perform(&self, a: PowerAction) -> BResult<()> {
        let Some(argv) = self.commands.command(a) else {
            // The tab does not offer it; a stale palette or key still ends in a sentence, not a run.
            return Err(BackendError::NotConfigured(format!("{} is not configured in bar.toml's [quick]", a.label())));
        };
        // Started detached, like the bar starts them: the user's command is not timed (the TUI
        // would kill it after its 2 s limit) and its exit status is not waited for; only a program
        // that cannot start is reported.
        self.start(argv)
    }

    fn entry(&self, i: usize) -> BResult<()> {
        let Some(row) = self.commands.power.entry.get(i) else {
            return Err(BackendError::NotConfigured("no such row in bar.toml's [[power.entry]]".into()));
        };
        // The argv as given, never through a shell, started detached as the menu does.
        self.start(&row.run)
    }
}

#[cfg(test)]
mod tests;
