//! The start of a watched program by `SystemExecutor`: its child, its pidfd, its output file.

use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

use super::pre_exec::unblock_signals;
use crate::exec::error::ExecError;
use crate::exec::system::{SystemExecutor, io_err, kill_group};
use crate::exec::watched::Watched;
use crate::exec::watched_child::{WatchedChild, pidfd_open, watched_stdout};

impl SystemExecutor {
    /// The one start of a watched program: `die_with_parent` asks for SIGINT when the launching
    /// thread dies (`Executor::spawn_watched`), none for `spawn_watched_free`. Its standard input is
    /// `/dev/null`; the output file is checked before anything starts.
    pub(in crate::exec) fn spawn_watched_as(
        &self,
        prog: &str,
        args: &[&str],
        stdout: Option<&std::path::Path>,
        die_with_parent: bool,
    ) -> Result<Box<dyn Watched>, ExecError> {
        self.refuse_when_closed()?;
        let out = watched_stdout(stdout)?;
        Ok(Box::new(self.start_watched_child(prog, args, out, die_with_parent)?))
    }

    fn refuse_when_closed(&self) -> Result<(), ExecError> {
        if self.running.lock().unwrap_or_else(std::sync::PoisonError::into_inner).closed {
            return Err(ExecError::Io("alpheus is shutting down".into()));
        }
        Ok(())
    }

    /// The child of a watched program with its pidfd, standard error nowhere.
    fn start_watched_child(&self, prog: &str, args: &[&str], out: Stdio, die_with_parent: bool) -> Result<WatchedChild, ExecError> {
        let parent = std::process::id();
        let mut command = Command::new(prog);
        command.args(args).stdin(Stdio::null()).stdout(out).stderr(Stdio::null()).process_group(0);
        // SAFETY: as in `capture`: only async-signal-safe calls between fork and exec (sigprocmask,
        // prctl, getppid, _exit).
        unsafe {
            command.pre_exec(move || {
                unblock_signals()?;
                if die_with_parent {
                    if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGINT) != 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                    if libc::getppid() as u32 != parent {
                        libc::_exit(1);
                    }
                }
                Ok(())
            });
        }
        let mut child = command.spawn().map_err(io_err)?;
        let pid = child.id();
        // Without a pidfd nobody could hear the end without a thread or a timer: the program is
        // given up at once rather than left unwatched.
        let Some(pidfd) = pidfd_open(pid) else {
            kill_group(pid);
            let _ = child.wait();
            return Err(ExecError::Io("no pidfd for the program".into()));
        };
        Ok(WatchedChild { child, pidfd, ended: None, released: false })
    }
}
