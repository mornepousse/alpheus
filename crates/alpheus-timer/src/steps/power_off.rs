//! The shutdown's steps: its refusal, the warning's wait for the server, and the power off command.
//! It also holds the step a clock check takes.

use crate::poweroff::shutdown::{Shutdown, warning_holds};
use crate::poweroff::shutdown_step::{ShutdownStep, next};
use alpheus_common::exec::executor::Executor;
use alpheus_common::exec::watched::Watched;
use std::time::{Duration, Instant};

/// How long a due warning waits for the notification server to own its name, at most.
pub const SERVER_GRACE: Duration = Duration::from_secs(10);

/// What a `--timer shutdown` verb is refused for, if it is: no command to run at the end.
pub fn shutdown_refusal(poweroff: &[String]) -> Option<&'static str> {
    poweroff.is_empty().then_some("no [quick] poweroff command is set")
}

/// Whether a due warning must wait: the notifications module is on, its server does not hold the
/// name yet, and the grace is not spent. Past it the warning goes out anyway (the chip and the log
/// still say it), so a missing server never stops the power off from being announced.
pub fn warning_waits(module_on: bool, serving: bool, waited: Duration) -> bool {
    module_on && !serving && waited < SERVER_GRACE
}

/// The wait of a due warning for the server, after a check: kept while a warning is due, gone
/// otherwise. The grace deadline is armed from it, so one left behind would re-arm a past instant
/// forever.
pub fn deferral_after(since: Option<Instant>, warn_due: bool) -> Option<Instant> {
    since.filter(|_| warn_due)
}

/// What a clock check does to the shutdown `s` (`warned` or not) at `now`: the shutdown after it
/// (None once it powers off), whether it is warned, and the step due. A warning moves the end to a
/// minute from now when it is nearer, so the power off is never sooner than a minute after the
/// warning, and never before it.
///
/// `locked` says whether the session is locked. It is asked when a step is due, and while a warning
/// is in force (its minute runs: the wiring looks every `LOCK_SAMPLE_MS`), never at rest. A step due
/// under the lock is held: the notice would sit under the lock screen, unseen, and its minute would
/// run out behind it. A lock seen during the minute does the same: the warning stops counting, so
/// that the unlock, however soon, finds the end near and gives the warning again, with its whole
/// minute.
pub fn shutdown_step(
    s: Shutdown,
    warned: Option<u64>,
    mono_elapsed: Duration,
    now: u64,
    locked: impl FnOnce() -> bool,
) -> (Option<Shutdown>, Option<u64>, Option<ShutdownStep>) {
    // A warning the machine slept through, even briefly, or that the clock went back before is as
    // good as none: it is given again, and its minute starts over.
    let holds = warning_holds(&s, warned, mono_elapsed, now);
    let step = next(&s, now, holds).1;
    if (step.is_some() || holds) && locked() {
        return (Some(s), None, None);
    }
    match step {
        Some(step @ ShutdownStep::Warn { .. }) => (Some(s.warned_at(now)), Some(now), Some(step)),
        Some(ShutdownStep::PowerOff) => (None, None, Some(ShutdownStep::PowerOff)),
        None => (Some(s), warned.filter(|_| holds), None),
    }
}

/// Runs the `[quick] poweroff` command `argv`, never through a shell, as a watched child that does not die with
/// the daemon: its end is heard on its pidfd, never waited for. Err holds the log line of a command that did not start:
/// a fixed word, with the kind of the failure, never the command.
pub fn spawn_poweroff(exec: &dyn Executor, argv: &[String]) -> Result<Box<dyn Watched>, String> {
    let Some((program, args)) = argv.split_first() else { return Err("timer: shutdown has no poweroff command".into()) };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    exec.spawn_watched_free(program, &args)
        .map_err(|e| format!("timer: shutdown power off could not start ({})", alpheus_base::log::exec_word(&e)))
}

/// How a power off command that ended with `exit` (`Watched::try_exit`: None when a signal ended
/// it) is told: its log line, and whether the user is told too. Only a non-zero exit is a failure
/// (a refusal by polkit or an inhibitor, a program that is not there). An end by a signal is not:
/// the session's teardown signals the command of a power off that is really happening. The line
/// holds a number or a word, never the command.
pub fn poweroff_end(exit: Option<i32>) -> (String, bool) {
    match exit {
        Some(0) => ("timer: shutdown command ended".into(), false),
        Some(code) => (format!("timer: shutdown power off failed (exit {code})"), true),
        None => ("timer: shutdown command ended by a signal".into(), false),
    }
}
