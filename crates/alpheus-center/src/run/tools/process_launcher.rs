//! `ProcessLauncher`, the real launcher: the program run and waited for, Ctrl+C kept from the control center.

use super::launcher::Launcher;
use std::io;
use std::process::Command;
use std::sync::Mutex;

/// The SIGINT/SIGQUIT handlers are GLOBAL process state (not data owned by
/// `ProcessLauncher`): two parallel calls to `run` (only in tests; alpheus
/// never launches more than one at a time) would fight over the same
/// handler. Without this lock, one call could restore the original handler
/// while the other's child is still sending its SIGINT to the group,
/// killing the whole binary instead of just the intended tool. The lock is
/// held for the whole call (install → wait for the child → restore), which
/// also serializes the tests that run it.
static SIGNALS: Mutex<()> = Mutex::new(());

/// The real launcher: runs the program with `std::process::Command` and waits for it.
pub struct ProcessLauncher {
    newt_colors: Option<&'static str>,
}

impl ProcessLauncher {
    /// `newt_colors`: the palette to hand to the tool (`newt_colors`), `None` to leave its
    /// environment untouched.
    pub fn new(newt_colors: Option<&'static str>) -> Self {
        Self { newt_colors }
    }

    /// The palette this launcher hands to the tool.
    pub fn newt_colors(&self) -> Option<&'static str> {
        self.newt_colors
    }
}

impl Launcher for ProcessLauncher {
    fn run(&mut self, argv: &[String]) -> Result<(), String> {
        let Some((prog, args)) = argv.split_first() else {
            return Err("empty command".into());
        };
        // A poisoned mutex (a previous call panicked while holding the
        // lock) must not block later launches: the protected data is `()`,
        // a poisoning can't corrupt anything in it.
        let _guard = SIGNALS.lock().unwrap_or_else(|e| e.into_inner());
        // Outside raw mode, Ctrl+C in the tool sends SIGINT to the whole
        // foreground group, alpheus included. An EMPTY handler protects
        // alpheus; the tool itself gets the default behavior back at its
        // own exec (a handler is not inherited, unlike SIG_IGN).
        let handler = ignore_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
        // SAFETY: signal(2) with an empty handler (async-signal-safe).
        let (old_int, old_quit) = unsafe { (libc::signal(libc::SIGINT, handler), libc::signal(libc::SIGQUIT, handler)) };
        let mut cmd = Command::new(prog);
        cmd.args(args);
        // Only newt programs (nmtui, nmtui-edit) read it; the others ignore it.
        if let Some(palette) = self.newt_colors {
            cmd.env("NEWT_COLORS", palette);
        }
        let status = cmd.status();
        // SAFETY: restores the previous handlers.
        unsafe {
            libc::signal(libc::SIGINT, old_int);
            libc::signal(libc::SIGQUIT, old_quit);
        }
        match status {
            Ok(s) if s.success() => Ok(()),
            Ok(s) => Err(format!("{prog} exited with an error ({s})")),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Err(format!("{prog} not found")),
            Err(e) => Err(format!("{prog}: {e}")),
        }
    }
}

/// A signal handler that does nothing: see `SIGNALS` and `ProcessLauncher::run`.
extern "C" fn ignore_signal(_: libc::c_int) {}
