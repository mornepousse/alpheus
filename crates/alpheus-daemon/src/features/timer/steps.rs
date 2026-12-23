//! The focus timer's steps that need no app: the effects and log lines of an end, the load of the saved
//! state, the shutdown's step and its lock hold, and the commands it spawns.
//!
//! Never: wait for the sound or the power off command, log a command or a path, or panic.
//! See: docs/features/timer.md

use crate::features::timer::shutdown::{self, Shutdown, ShutdownStep, warning_holds};
use crate::features::timer::{Change, End, Lengths, Phase, Timer as Model, length_text};
use alpheus_common::exec::{Executor, Watched};
use std::time::{Duration, Instant};

/// The most a deadline looks ahead, in milliseconds: the longest timer is a day, and a running
/// end read back from the file is at most 25 hours ahead. A longer wait is cut to this.
const WAIT_MAX_MS: u64 = 25 * 3_600_000;
/// Two deadlines this close are the same one: `TimerApp::sync` leaves an armed deadline alone rather
/// than re-arm it for a few milliseconds' difference, so the clock tick does not re-arm a timer
/// already set.
const SAME_DEADLINE: Duration = Duration::from_millis(5);

/// The most a held step waits for its next real look, counted from the last one: the once-a-minute
/// recheck. Every check that finds the step held (the deadline, the clock's minute tick, answered
/// from the memo) moves the deadline a minute on, so without this cap a check that lands inside
/// `HELD_MEMO` pushes the next real look to its own time plus a minute: up to 90 s after the last
/// look, and an unlock goes unseen for that long.
const HELD_RECHECK: Duration = Duration::from_millis(shutdown::WARN_MS);

/// The lock bookkeeping after a clock check: whether a step is held, when the session was last
/// really looked at, and the log line the change calls for.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Hold {
    pub(crate) held: bool,
    pub(crate) seen: Option<Instant>,
    pub(crate) line: Option<&'static str>,
}

/// What the check's lookup (`looked`: None when none was made, Some(locked) otherwise; `memo` says
/// a locked answer came from the memo) does to the bookkeeping (`held`, `seen`) at `now`. A check
/// that made no look has nothing due and nothing held (a wall clock stepped back before the
/// warning): whatever was held is let go, silently.
pub(crate) fn hold_after(looked: Option<bool>, memo: bool, held: bool, seen: Option<Instant>, now: Instant) -> Hold {
    match looked {
        Some(true) => {
            Hold { held: true, seen: if memo { seen } else { Some(now) }, line: (!held).then_some("timer: shutdown waits for the unlock") }
        }
        Some(false) if held => Hold { held: false, seen: None, line: Some("timer: shutdown goes on after the unlock") },
        Some(false) => Hold { held, seen, line: None },
        None => Hold { held: false, seen: None, line: None },
    }
}

/// When the shutdown's one deadline fires: the next step, the chip's minute or the warning's next
/// look at the lock (`shutdown::wake`), the server grace of a deferred warning, and, while a step is
/// held (`lock_seen`, Some only then), never later than `HELD_RECHECK` after the last real look.
/// The cap applies only while a step is due or a warning in force, the cases where a check looks at
/// the lock: with none (a wall clock stepped back) it would name an instant nothing can answer, and
/// the deadline would spin. It is never in the past: `mono` at the earliest.
pub(crate) fn shutdown_at(
    s: Option<Shutdown>,
    warned: Option<u64>,
    warned_elapsed: Duration,
    now: u64,
    mono: Instant,
    lock_seen: Option<Instant>,
    grace: Option<Instant>,
) -> Option<Instant> {
    let at = s.and_then(|s| {
        let holds = warning_holds(&s, warned, warned_elapsed, now);
        let at = shutdown::wake(&s, now, holds).and_then(|t| mono.checked_add(wait_for(t, now)))?;
        let looks = holds || shutdown::next(&s, now, holds).1.is_some();
        Some(match lock_seen {
            Some(seen) if looks => at.min((seen + HELD_RECHECK).max(mono)),
            _ => at,
        })
    });
    let grace = grace.filter(|_| s.is_some());
    match (at, grace) {
        (Some(a), Some(g)) => Some(a.min(g)),
        (a, g) => a.or(g),
    }
}

/// What an end does besides writing the log line: whether to notify and whether to play the sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Effects {
    pub notify: bool,
    pub sound: bool,
}

/// What an end does, given whether the notification server is `serving` (it owns its D-Bus name),
/// whether do-not-disturb is on, and the `sound` command from `[timer]`.
///
/// The notice goes to the server whenever it is serving, even under do-not-disturb: the server
/// applies do-not-disturb itself, with no bubble but the history and the bell still keep the
/// notice. The sound plays only if a command is set and do-not-disturb is off. See
/// docs/decisions.md, "Under do-not-disturb the end goes to the history only".
pub(crate) fn effects(serving: bool, dnd: bool, sound: &[String]) -> Effects {
    Effects { notify: serving, sound: !dnd && !sound.is_empty() }
}

/// The change to make when the popup closes: `Seen` if the timer reads `done`, else none.
///
/// An end the popup showed is seen by the time it closes: the chip must not say `done` about
/// something the popup already said. See docs/decisions.md, "`done` is cleared by looking, and is
/// never saved".
pub(crate) fn seen_at_close(m: &Model) -> Option<Change> {
    matches!(m, Model::Idle { done: true }).then_some(Change::Seen)
}

/// The total length of a countdown, for the `added` line; None for any other timer.
fn total_of(t: &Model) -> Option<u64> {
    match t {
        Model::Countdown { total, .. } => Some(*total),
        _ => None,
    }
}

/// The log line a change makes (the words are fixed: see docs/decisions.md, "Logs carry fixed
/// words and numbers only"). None when the change was not worth a line: `Seen`, or a change with
/// nothing to act on.
// a Toggle is logged as the pause or resume it stands for.
#[allow(clippy::match_same_arms)]
pub(crate) fn change_line(before: &Model, after: &Model, c: Change, _l: &Lengths) -> Option<String> {
    if before == after {
        return None;
    }
    // `?` on the `total_of` calls gives None (no line) if a countdown's length is missing.
    Some(match c {
        Change::Seen => return None,
        Change::Countdown(_) => format!("timer: countdown started ({})", length_text(total_of(after)?)),
        Change::Pomodoro => "timer: pomodoro started".into(),
        Change::Stopwatch => "timer: stopwatch started".into(),
        Change::Pause => "timer: paused".into(),
        Change::Resume => "timer: resumed".into(),
        Change::Toggle if before.running() => "timer: paused".into(),
        Change::Toggle => "timer: resumed".into(),
        Change::Add(_) => {
            let added = total_of(after)?.saturating_sub(total_of(before)?);
            format!("timer: added {}", length_text(added))
        }
        Change::Skip => match after {
            Model::Pomodoro { phase: Phase::ShortBreak, .. } => "timer: skipped to short break".into(),
            Model::Pomodoro { phase: Phase::LongBreak, .. } => "timer: skipped to long break".into(),
            Model::Pomodoro { phase: Phase::Work, .. } => "timer: skipped to work".into(),
            _ => "timer: skipped to the end".into(),
        },
        Change::Stop => "timer: stopped".into(),
    })
}

/// The log line of an end, in fixed words. The stopwatch's stop at 24 hours only logs: see
/// docs/decisions.md, "The 24-hour stopwatch stop is silent".
pub(crate) fn end_line(end: End) -> &'static str {
    match end {
        End::Countdown { .. } => "timer: countdown ended",
        End::WorkDone { .. } => "timer: pomodoro work ended",
        End::BreakDone { .. } => "timer: pomodoro break ended",
        End::SetDone { .. } => "timer: pomodoro set ended",
        End::StopwatchCap => "timer: stopwatch stopped at 24 h",
    }
}

/// Starts the end's sound as given: the program and its arguments, never through a shell, and
/// never waited for. Returns the log line of a failure, or None when it started (or no command is
/// set). The line never holds the command itself, which may name the user.
pub(crate) fn spawn_sound(exec: &dyn Executor, argv: &[String]) -> Option<String> {
    // The first word is the program, the rest its arguments; an empty list means no sound is set.
    let (program, args) = argv.split_first()?;
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match exec.spawn(program, &args) {
        Ok(()) => None,
        Err(e) => Some(format!("timer: sound could not start ({})", alpheus_base::log::exec_word(&e))),
    }
}

/// How long to wait until `target_ms`, from `now_ms` (both Unix milliseconds): zero once the
/// target is past, and never more than 25 hours.
pub(crate) fn wait_for(target_ms: u64, now_ms: u64) -> Duration {
    Duration::from_millis(target_ms.saturating_sub(now_ms).min(WAIT_MAX_MS))
}

/// The pure step the clock check takes: the timer once its end has passed (one end, never two),
/// what ended, and whether the state file must be written (it must, whenever something ended).
pub(crate) fn step(model: Model, l: &Lengths, now: u64) -> (Model, Option<End>, bool) {
    let (next, end) = model.due(l, now);
    (next, end, end.is_some())
}

/// A change at `now`, with an end that is already due applied first. Returns the timer after that
/// end, what ended, and the timer after the change.
///
/// This order matters: after a laptop resumes, a click on Pause or an Add must not pause or
/// extend a timer that has already ended. The end comes first, so the change finds nothing to act
/// on.
pub(crate) fn change_step(model: Model, c: Change, l: &Lengths, now: u64) -> (Model, Option<End>, Model) {
    let (due, end, _) = step(model, l, now);
    (due, end, due.apply(c, l, now))
}

/// What a state file read at start makes of the timer.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Loaded {
    pub model: Model,
    /// The shutdown on file, even one whose end has passed: the wiring warns first.
    pub shutdown: Option<Shutdown>,
    /// Why a shutdown on file was dropped, if it was.
    pub dropped: Option<Dropped>,
    /// The file was there and unreadable (to be dropped).
    pub unreadable: bool,
    /// An end passed while the daemon was not running (applied once, silently).
    pub ended: bool,
}

/// Why a shutdown on file is not kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Dropped {
    /// Saved by an earlier boot (the state directory outlives a reboot), or of an unknown age.
    BeforeBoot,
    /// `[quick] poweroff` is empty: there is nothing to run at the end.
    NoPoweroff,
}

impl Dropped {
    /// The log line, a fixed word.
    pub(crate) fn line(self) -> &'static str {
        match self {
            Dropped::BeforeBoot => "timer: shutdown from before this boot, dropped",
            Dropped::NoPoweroff => "timer: shutdown dropped (no poweroff command)",
        }
    }
}

/// What `load` needs to know about the machine, read by the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LoadCtx {
    /// This boot's start, in Unix seconds (`/proc/stat`'s `btime`); None when unreadable, which
    /// drops any shutdown on file.
    pub boot_secs: Option<u64>,
    /// `[quick] poweroff` is set.
    pub has_poweroff: bool,
}

/// `/proc/stat`'s `btime` line: the boot time in Unix seconds.
pub(crate) fn parse_btime(text: &str) -> Option<u64> {
    text.lines().find_map(|l| l.strip_prefix("btime ")).and_then(|v| v.trim().parse().ok())
}

/// This boot's start in Unix seconds, read once at load; None when `/proc/stat` cannot be read.
pub(crate) fn boot_time_secs() -> Option<u64> {
    std::fs::read_to_string("/proc/stat").ok().as_deref().and_then(parse_btime)
}

/// What a `--timer shutdown` verb is refused for, if it is: no command to run at the end.
pub(crate) fn shutdown_refusal(poweroff: &[String]) -> Option<&'static str> {
    poweroff.is_empty().then_some("no [quick] poweroff command is set")
}

/// How long a due warning waits for the notification server to own its name, at most.
pub(crate) const SERVER_GRACE: Duration = Duration::from_secs(10);

/// Whether a due warning must wait: the notifications module is on, its server does not hold the
/// name yet, and the grace is not spent. Past it the warning goes out anyway (the chip and the log
/// still say it), so a missing server never stops the power off from being announced.
pub(crate) fn warning_waits(module_on: bool, serving: bool, waited: Duration) -> bool {
    module_on && !serving && waited < SERVER_GRACE
}

/// The wait of a due warning for the server, after a check: kept while a warning is due, gone
/// otherwise. The grace deadline is armed from it, so one left behind would re-arm a past instant
/// forever.
pub(crate) fn deferral_after(since: Option<Instant>, warn_due: bool) -> Option<Instant> {
    since.filter(|_| warn_due)
}

/// Reads the state file's text (None when there is no file) into the timer to start with.
pub(crate) fn load(text: Option<&str>, l: &Lengths, now: u64, ctx: &LoadCtx) -> Loaded {
    // No file, or a file we cannot read: start idle.
    let idle = Model::Idle { done: false };
    let Some(text) = text else { return Loaded { model: idle, shutdown: None, dropped: None, unreadable: false, ended: false } };
    let Some((model, shutdown)) = Model::parse_pair(text, now) else {
        return Loaded { model: idle, shutdown: None, dropped: None, unreadable: true, ended: false };
    };
    // A shutdown is kept only if it can run and was scheduled during this boot: a file left by an
    // earlier session must never power the machine off after the next login.
    let (shutdown, dropped) = match shutdown {
        Some(_) if !ctx.has_poweroff => (None, Some(Dropped::NoPoweroff)),
        Some(s) if ctx.boot_secs.is_none_or(|b| s.set < b.saturating_mul(1000)) => (None, Some(Dropped::BeforeBoot)),
        other => (other, None),
    };
    // An end that passed while the daemon was not running is applied now, once.
    let (model, end, _) = step(model, l, now);
    Loaded { model, shutdown, dropped, unreadable: false, ended: end.is_some() }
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
pub(crate) fn shutdown_step(
    s: Shutdown,
    warned: Option<u64>,
    mono_elapsed: Duration,
    now: u64,
    locked: impl FnOnce() -> bool,
) -> (Option<Shutdown>, Option<u64>, Option<ShutdownStep>) {
    // A warning the machine slept through, even briefly, or that the clock went back before is as
    // good as none: it is given again, and its minute starts over.
    let holds = warning_holds(&s, warned, mono_elapsed, now);
    let step = shutdown::next(&s, now, holds).1;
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
pub(crate) fn spawn_poweroff(exec: &dyn Executor, argv: &[String]) -> Result<Box<dyn Watched>, String> {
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
pub(crate) fn poweroff_end(exit: Option<i32>) -> (String, bool) {
    match exit {
        Some(0) => ("timer: shutdown command ended".into(), false),
        Some(code) => (format!("timer: shutdown power off failed (exit {code})"), true),
        None => ("timer: shutdown command ended by a signal".into(), false),
    }
}

/// Whether two instants are within `SAME_DEADLINE` of each other, in either order.
pub(super) fn same_deadline(a: Instant, b: Instant) -> bool {
    a.saturating_duration_since(b) < SAME_DEADLINE && b.saturating_duration_since(a) < SAME_DEADLINE
}
