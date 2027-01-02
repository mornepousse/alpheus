//! Tests of the timer's wiring (`app.rs`) that need no running daemon: its pure helpers (what an
//! end does, the log lines, the sound, the wait, the clock check, loading the state file). A fake
//! executor stands in for the real one, so no program is ever started.

use super::*;
use alpheus_common::exec::argv::Argv;
use alpheus_common::exec::error::ExecError;
use alpheus_common::exec::fake::FakeExecutor;
use alpheus_notify::notify::CloseReason;
use alpheus_timer::focus::phase::Phase;
use alpheus_timer::focus::run::Run;
use alpheus_timer::focus::saved::saved_pair;
use alpheus_timer::focus::timer::{MAX_MS, MINUTE_MS};
use alpheus_timer::popup::timer_action::TimerAction;
use alpheus_timer::poweroff::shutdown::{self, WARN_MS};
use alpheus_timer::poweroff::shutdown_step::{LOCK_SAMPLE_MS, ShutdownStep};
use alpheus_timer::steps::deadline::{same_deadline, shutdown_at, wait_for};
use alpheus_timer::steps::dropped::Dropped;
use alpheus_timer::steps::due::seen_at_close;
use alpheus_timer::steps::effects::Effects;
use alpheus_timer::steps::hold::{Hold, hold_after};
use alpheus_timer::steps::load_ctx::parse_btime;
use alpheus_timer::steps::loaded::Loaded;
use alpheus_timer::steps::power_off::{self, SERVER_GRACE, deferral_after, poweroff_end, shutdown_step, warning_waits};
use std::time::Duration;

/// The same lengths as the model's tests: 25 minutes of work, 5 and 15 of break, 4 rounds.
const L: Lengths = Lengths { work: 25 * MINUTE_MS, short: 5 * MINUTE_MS, long: 15 * MINUTE_MS, rounds: 4 };
/// The instant every test starts from (Unix milliseconds).
const T0: u64 = 1_000_000_000;
/// A timer with nothing running and nothing to dismiss.
const IDLE: Model = Model::Idle { done: false };
/// A machine booted long before `T0`, with a poweroff command.
const CTX: LoadCtx = LoadCtx { boot_secs: Some(T0 / 1000 - 3_600), has_poweroff: true };

/// A Pomodoro phase that is running and ends at `end`.
fn running_pomodoro(end: u64, phase: Phase, round: u8) -> Model {
    Model::Pomodoro { run: Run::Running(end), phase, round }
}

/// A sound command; it is never run, the tests only check whether one is set.
fn sound() -> Vec<String> {
    vec!["x".to_string()]
}

/// `effects` of a sound written as words, none for no sound.
fn effects(serving: bool, dnd: bool, sound: &[String]) -> Effects {
    alpheus_timer::steps::effects::effects(serving, dnd, Argv::new(sound.to_vec()).ok().as_ref())
}

/// `shutdown_refusal` of a `poweroff` written as words, none for no command.
fn shutdown_refusal(poweroff: &[String]) -> Option<&'static str> {
    power_off::shutdown_refusal(Argv::new(poweroff.to_vec()).ok().as_ref())
}

/// `power_off::spawn_poweroff` of a command written as words, none for no command.
fn spawn_poweroff(exec: &dyn alpheus_common::exec::executor::Executor, argv: &[String]) -> Result<Box<dyn Watched>, String> {
    power_off::spawn_poweroff(exec, Argv::new(argv.to_vec()).ok().as_ref())
}

#[test]
fn effects_follow_dnd_serving_and_the_sound() {
    assert_eq!(effects(true, false, &sound()), Effects { notify: true, sound: true });
    assert_eq!(effects(true, true, &sound()), Effects { notify: true, sound: false });
    assert_eq!(effects(false, false, &sound()), Effects { notify: false, sound: true });
    assert_eq!(effects(false, true, &sound()), Effects { notify: false, sound: false });
    assert_eq!(effects(true, false, &[]), Effects { notify: true, sound: false });
}

#[test]
fn change_lines_are_fixed_words() {
    let line = |before: Model, c: Change| change_line(&before, &before.apply(c, &L, T0), c, &L);
    assert_eq!(line(IDLE, Change::Countdown(1_500_000)).as_deref(), Some("timer: countdown started (25 min)"));
    assert_eq!(line(IDLE, Change::Countdown(90_000)).as_deref(), Some("timer: countdown started (1 min 30 s)"));
    assert_eq!(line(IDLE, Change::Pomodoro).as_deref(), Some("timer: pomodoro started"));
    assert_eq!(line(IDLE, Change::Stopwatch).as_deref(), Some("timer: stopwatch started"));
    let running = IDLE.apply(Change::Countdown(1_500_000), &L, T0);
    let paused = running.apply(Change::Pause, &L, T0);
    assert_eq!(line(running, Change::Pause).as_deref(), Some("timer: paused"));
    assert_eq!(line(running, Change::Toggle).as_deref(), Some("timer: paused"));
    assert_eq!(line(paused, Change::Resume).as_deref(), Some("timer: resumed"));
    assert_eq!(line(paused, Change::Toggle).as_deref(), Some("timer: resumed"));
    assert_eq!(line(running, Change::Add(60_000)).as_deref(), Some("timer: added 1 min"));
    assert_eq!(line(running, Change::Stop).as_deref(), Some("timer: stopped"));
    assert_eq!(line(running_pomodoro(T0 + 1, Phase::Work, 1), Change::Skip).as_deref(), Some("timer: skipped to short break"));
    assert_eq!(line(running_pomodoro(T0 + 1, Phase::Work, 4), Change::Skip).as_deref(), Some("timer: skipped to long break"));
    assert_eq!(line(running_pomodoro(T0 + 1, Phase::ShortBreak, 1), Change::Skip).as_deref(), Some("timer: skipped to work"));
    assert_eq!(line(running_pomodoro(T0 + 1, Phase::LongBreak, 4), Change::Skip).as_deref(), Some("timer: skipped to the end"));
    assert_eq!(line(IDLE, Change::Pause), None, "nothing to pause");
    assert_eq!(line(IDLE, Change::Skip), None, "nothing to skip");
    let done = Model::Idle { done: true };
    assert_eq!(line(done, Change::Seen), None, "Seen says nothing");
    assert_eq!(change_line(&running, &running, Change::Seen, &L), None);
}

#[test]
fn each_end_has_its_fixed_log_line() {
    assert_eq!(end_line(End::Countdown { total: 1 }), "timer: countdown ended");
    assert_eq!(end_line(End::WorkDone { next: Phase::ShortBreak }), "timer: pomodoro work ended");
    assert_eq!(end_line(End::BreakDone { round: 2 }), "timer: pomodoro break ended");
    assert_eq!(end_line(End::SetDone { rounds: 4 }), "timer: pomodoro set ended");
    assert_eq!(end_line(End::StopwatchCap), "timer: stopwatch stopped at 24 h");
}

#[test]
fn the_sound_spawns_its_argv_and_logs_no_command() {
    let fake = FakeExecutor::new();
    fake.ok("touch /fictional/rang", "");
    let argv = Argv::fixed(&["touch", "/fictional/rang"]);
    assert_eq!(spawn_sound(&fake, &argv), None);
    assert_eq!(fake.calls(), ["touch /fictional/rang"]);
    let fake = FakeExecutor::new();
    let mine = Argv::fixed(&["/home/someone/bin/ring", "--user", "someone"]);
    let line = spawn_sound(&fake, &mine).unwrap_or_default();
    assert_eq!(line, "timer: sound could not start (not found)");
    assert!(!line.contains("someone") && !line.contains("ring"), "never the command: {line}");
    for (e, word) in [(ExecError::Io("/home/someone/x: busy".into()), "io"), (ExecError::Timeout, "timeout")] {
        let fake = FakeExecutor::new();
        fake.respond("ring", Err(e));
        let line = spawn_sound(&fake, &Argv::fixed(&["ring"])).unwrap_or_default();
        assert_eq!(line, format!("timer: sound could not start ({word})"), "a kind word, never the error's text");
    }
}

#[test]
fn the_wait_for_a_target_is_zero_when_past_and_never_overflows() {
    assert_eq!(wait_for(10, 0), Duration::from_millis(10));
    assert_eq!(wait_for(0, 10), Duration::ZERO);
    assert_eq!(wait_for(u64::MAX, 0), Duration::from_millis(25 * 3_600_000));
}

#[test]
fn the_clock_check_applies_one_end_and_says_to_save() {
    let (m, end, save) = step(running_pomodoro(T0, Phase::Work, 1), &L, T0 + 5_000);
    assert_eq!(end, Some(End::WorkDone { next: Phase::ShortBreak }));
    assert_eq!(m, running_pomodoro(T0 + 5_000 + L.short, Phase::ShortBreak, 1), "one phase only, started now");
    assert!(save);
    let before = running_pomodoro(T0 + 1_000, Phase::Work, 1);
    assert_eq!(step(before, &L, T0), (before, None, false));
    assert_eq!(step(IDLE, &L, T0), (IDLE, None, false));
    let (m, end, save) = step(Model::Countdown { run: Run::Running(T0), total: MINUTE_MS }, &L, T0);
    assert_eq!((m, end.is_some(), save), (Model::Idle { done: true }, true, true));
}

#[test]
fn loading_reads_a_good_file_drops_a_bad_one_and_ends_silently() {
    let l = load(None, &L, T0, &CTX);
    assert_eq!(l, Loaded { model: IDLE, shutdown: None, dropped: None, unreadable: false, ended: false });
    let running = running_pomodoro(T0 + 60_000, Phase::Work, 2);
    let l = load(running.saved().as_deref(), &L, T0, &CTX);
    assert_eq!(l, Loaded { model: running, shutdown: None, dropped: None, unreadable: false, ended: false });
    for bad in ["", "garbage", "countdown running 1 2 3", "countdown paused 999 999"] {
        let l = load(Some(bad), &L, T0, &CTX);
        assert_eq!(l, Loaded { model: IDLE, shutdown: None, dropped: None, unreadable: true, ended: false }, "{bad:?}");
    }
    let late = Model::Countdown { run: Run::Running(T0 - 1), total: MAX_MS };
    let l = load(late.saved().as_deref(), &L, T0, &CTX);
    assert_eq!(l, Loaded { model: Model::Idle { done: true }, shutdown: None, dropped: None, unreadable: false, ended: true });
}

#[test]
fn a_deadline_already_armed_for_that_instant_stays() {
    let t = Instant::now();
    assert!(same_deadline(t, t + Duration::from_millis(4)));
    assert!(same_deadline(t + Duration::from_millis(4), t));
    assert!(!same_deadline(t, t + Duration::from_millis(6)));
    assert!(!same_deadline(t + Duration::from_millis(6), t));
}

/// A change after a resume applies the end that passed first: Pause on a countdown whose end is
/// behind us is "ended" (done), never "paused"; a change before the end is just the change.
#[test]
fn a_due_end_is_applied_before_the_change() {
    let ended = Model::Countdown { run: Run::Running(T0 - 1), total: 60_000 };
    let (due, end, after) = change_step(ended, Change::Pause, &L, T0);
    assert_eq!(end, Some(End::Countdown { total: 60_000 }));
    assert_eq!((due, after), (Model::Idle { done: true }, Model::Idle { done: true }), "nothing left to pause");
    let (_, end, after) = change_step(ended, Change::Add(60_000), &L, T0);
    assert_eq!((end, after), (Some(End::Countdown { total: 60_000 }), Model::Idle { done: true }), "nor to extend");
    let running = Model::Countdown { run: Run::Running(T0 + 30_000), total: 60_000 };
    let (due, end, after) = change_step(running, Change::Pause, &L, T0);
    assert_eq!((due, end), (running, None));
    assert_eq!(after, Model::Countdown { run: Run::Paused(30_000), total: 60_000 });
    let (due, end, after) = change_step(IDLE, Change::Seen, &L, T0);
    assert_eq!((due, end, after), (IDLE, None, IDLE));
}

/// An end seen in the open popup is seen: closing it dismisses `done`, and only `done`.
#[test]
fn closing_the_popup_dismisses_a_done_chip_only() {
    assert_eq!(seen_at_close(&Model::Idle { done: true }), Some(Change::Seen));
    assert_eq!(seen_at_close(&IDLE), None);
    assert_eq!(seen_at_close(&running_pomodoro(T0 + 1000, Phase::Work, 1)), None);
    assert_eq!(seen_at_close(&Model::Stopwatch { run: Run::Paused(5) }), None);
}

/// What a shutdown at `end` does at `now`: after one clock check (warned or not before), the
/// session not locked.
fn check(end: u64, warned: Option<u64>, now: u64) -> (Option<Shutdown>, Option<u64>, Option<ShutdownStep>) {
    check_locked(end, warned, now, false)
}

/// The same check, the session `locked` or not.
fn check_locked(end: u64, warned: Option<u64>, now: u64, locked: bool) -> (Option<Shutdown>, Option<u64>, Option<ShutdownStep>) {
    // No sleep: the monotonic clock ran as long as the wall clock since the warning.
    let mono = Duration::from_millis(warned.map_or(0, |w| now.saturating_sub(w)));
    shutdown_step(Shutdown { end, set: T0 }, warned, mono, now, || locked)
}

#[test]
fn the_shutdown_check_warns_then_powers_off_and_never_at_once() {
    // Not yet: nothing happens, the shutdown stays.
    assert_eq!(check(T0 + 10 * MINUTE_MS, None, T0), (Some(Shutdown { end: T0 + 10 * MINUTE_MS, set: T0 }), None, None));
    // The warning: given once, and the end is kept.
    let end = T0 + 10 * MINUTE_MS;
    let (s, warned, due) = check(end, None, end - 30_000);
    assert_eq!(due, Some(ShutdownStep::Warn { at: end - 30_000 }));
    assert_eq!(warned, Some(end - 30_000));
    assert_eq!(s, Some(Shutdown { end: end + 30_000, set: T0 }), "a warning always has its minute");
    // A laptop that wakes long after the end: the warning, not the power off.
    let (s, warned, due) = check(T0, None, T0 + 3_600_000);
    assert_eq!((warned, due), (Some(T0 + 3_600_000), Some(ShutdownStep::Warn { at: T0 + 3_600_000 })));
    assert_eq!(s, Some(Shutdown { end: T0 + 3_600_000 + WARN_MS, set: T0 }));
    // Warned and the end reached: it goes, and nothing is left.
    assert_eq!(check(T0, Some(T0 - 30_000), T0), (None, None, Some(ShutdownStep::PowerOff)));
    // Warned, the end ahead: waits.
    assert_eq!(check(T0 + 5, Some(T0 - 1), T0), (Some(Shutdown { end: T0 + 5, set: T0 }), Some(T0 - 1), None));
}

#[test]
fn the_power_off_runs_the_configured_command_and_logs_no_command() {
    let fake = FakeExecutor::new();
    fake.watch_ok("systemctl", None);
    let argv = vec!["systemctl".to_string(), "poweroff".to_string()];
    assert!(spawn_poweroff(&fake, &argv).is_ok());
    assert_eq!(fake.calls(), ["systemctl poweroff"]);
    // A command that cannot start: the line says the kind, never the command.
    let mine = vec!["/home/someone/bin/off".to_string()];
    let fail = FakeExecutor::new();
    let Err(line) = spawn_poweroff(&fail, &mine) else { panic!("an unknown program cannot start") };
    assert_eq!(line, "timer: shutdown power off could not start (not found)");
    assert!(!line.contains("someone"), "{line}");
    let io = FakeExecutor::new();
    io.watch_err("off", ExecError::Io("/home/someone/x: busy".into()));
    let Err(line) = spawn_poweroff(&io, &["off".to_string()]) else { panic!("a refused start") };
    assert_eq!(line, "timer: shutdown power off could not start (io)", "a kind word, never the error's text");
    let none = FakeExecutor::new();
    let Err(line) = spawn_poweroff(&none, &[]) else { panic!("no command") };
    assert_eq!(line, "timer: shutdown has no poweroff command");
    assert!(none.calls().is_empty(), "nothing set: nothing spawned");
}

#[test]
fn only_a_non_zero_exit_is_a_failed_power_off() {
    assert_eq!(poweroff_end(Some(0)), ("timer: shutdown command ended".to_string(), false), "accepted: nothing to tell");
    // A refusal, a missing program under a shell: the user is told, with a number in the log.
    assert_eq!(poweroff_end(Some(1)), ("timer: shutdown power off failed (exit 1)".to_string(), true));
    assert_eq!(poweroff_end(Some(127)), ("timer: shutdown power off failed (exit 127)".to_string(), true));
    // A signal is the session's teardown reaching a power off that is really happening: not told.
    assert_eq!(poweroff_end(None), ("timer: shutdown command ended by a signal".to_string(), false));
}

/// The power off command may end the session before it returns: when its owner goes (the daemon
/// ends, a new power off replaces it), it is let run on, never killed.
#[test]
fn a_power_off_still_running_is_released_never_killed_when_dropped() {
    let fake = FakeExecutor::new();
    fake.watch_ok("systemctl", None);
    let child = spawn_poweroff(&fake, &["systemctl".to_string(), "poweroff".to_string()]).unwrap_or_else(|_| panic!("it starts"));
    let run = PowerOffRun { child: Some(child), watch: None };
    drop(run);
    let children = fake.children();
    assert!(children[0].released() && !children[0].killed(), "let run on, never killed");
}

#[test]
fn loading_keeps_a_shutdown_beside_the_timer_and_never_drops_a_late_one() {
    let running = running_pomodoro(T0 + 60_000, Phase::Work, 2);
    let s = Shutdown { end: T0 + 80 * MINUTE_MS, set: T0 };
    let text = saved_pair(&running, Some(&s)).unwrap_or_default();
    assert_eq!(
        load(Some(&text), &L, T0, &CTX),
        Loaded { model: running, shutdown: Some(s), dropped: None, unreadable: false, ended: false }
    );
    // A shutdown whose end is behind us is kept: the wiring warns first.
    let past = Shutdown { end: T0 - 1, set: T0 };
    let l = load(Some(&past.saved()), &L, T0, &CTX);
    assert_eq!(l, Loaded { model: IDLE, shutdown: Some(past), dropped: None, unreadable: false, ended: false });
    // A bad line drops both.
    let l = load(Some("shutdown nonsense"), &L, T0, &CTX);
    assert_eq!(l, Loaded { model: IDLE, shutdown: None, dropped: None, unreadable: true, ended: false });
}

#[test]
fn a_suspend_in_the_warning_minute_warns_again_and_never_powers_off_at_once() {
    let end = T0 + 10 * MINUTE_MS;
    let warned = Some(end - 30_000);
    // Slept through the end: the warning is given again, with a fresh minute.
    let late = end + 3_600_000;
    let (s, w, due) = check(end, warned, late);
    assert_eq!(due, Some(ShutdownStep::Warn { at: late }), "a warning, not the power off");
    assert_eq!(w, Some(late));
    assert_eq!(s, Some(Shutdown { end: late + WARN_MS, set: T0 }));
    // Woke a little late (within 5 s of the end): it still powers off, once warned for its minute.
    assert_eq!(check(end, warned, end + 5_000).2, Some(ShutdownStep::PowerOff));
    assert_eq!(check(end, warned, end + 5_001).2, Some(ShutdownStep::Warn { at: end + 5_001 }));
    // The clock went back before the warning: it does not count.
    let (s, w, due) = check(end, Some(end - 30_000), end - 120_000);
    assert_eq!((due, w), (None, None), "not warned any more, and not yet due");
    assert_eq!(s, Some(Shutdown { end, set: T0 }));
    let (_, w, due) = check(end, Some(end - 30_000), end - 31_000);
    assert_eq!(due, Some(ShutdownStep::Warn { at: end - 31_000 }), "back in the last minute: warned again");
    assert_eq!(w, Some(end - 31_000));
}

#[test]
fn a_shutdown_from_before_this_boot_is_dropped() {
    let boot_ms = T0 - 3_600_000;
    let text = |set: u64| Shutdown { end: T0 + 60_000, set }.saved();
    let ctx = LoadCtx { boot_secs: Some(boot_ms / 1000), has_poweroff: true };
    // Scheduled after the boot: kept.
    let kept = load(Some(&text(boot_ms + 5_000)), &L, T0, &ctx);
    assert_eq!(kept.shutdown, Some(Shutdown { end: T0 + 60_000, set: boot_ms + 5_000 }));
    assert_eq!(kept.dropped, None);
    // Scheduled before it, even with its end after the boot: dropped, with the reason.
    let old = load(Some(&text(boot_ms - 1)), &L, T0, &ctx);
    assert_eq!((old.shutdown, old.dropped), (None, Some(Dropped::BeforeBoot)));
    assert!(!old.unreadable, "not a bad file: the timer beside it still loads");
    // The old file format (no scheduled-at time) is dropped, the safe side.
    let legacy = load(Some(&format!("shutdown {}", T0 + 60_000)), &L, T0, &ctx);
    assert_eq!((legacy.shutdown, legacy.dropped), (None, Some(Dropped::BeforeBoot)));
    // An unknown boot time drops it too.
    let unknown = LoadCtx { boot_secs: None, has_poweroff: true };
    assert_eq!(load(Some(&text(T0)), &L, T0, &unknown).dropped, Some(Dropped::BeforeBoot));
    // The timer line beside a dropped shutdown is kept.
    let running = running_pomodoro(T0 + 60_000, Phase::Work, 2);
    let both = format!("{}\n{}", running.saved().unwrap_or_default(), text(boot_ms - 1));
    let l = load(Some(&both), &L, T0, &ctx);
    assert_eq!((l.model, l.shutdown, l.dropped), (running, None, Some(Dropped::BeforeBoot)));
    assert_eq!(Dropped::BeforeBoot.line(), "timer: shutdown from before this boot, dropped");
}

#[test]
fn the_boot_time_is_read_from_the_btime_line() {
    assert_eq!(parse_btime("cpu  1 2 3\nbtime 1700000000\nprocesses 5\n"), Some(1_700_000_000));
    for bad in ["", "cpu 1\n", "btime\n", "btime x\n", "xbtime 5\n"] {
        assert_eq!(parse_btime(bad), None, "{bad:?}");
    }
}

#[test]
fn no_poweroff_command_refuses_the_verb_and_drops_a_pending_shutdown() {
    assert_eq!(shutdown_refusal(&[]), Some("no [quick] poweroff command is set"));
    assert_eq!(shutdown_refusal(&["systemctl".to_string(), "poweroff".to_string()]), None);
    let s = Shutdown { end: T0 + 60_000, set: T0 };
    let none = LoadCtx { boot_secs: Some(T0 / 1000 - 3_600), has_poweroff: false };
    let l = load(Some(&s.saved()), &L, T0, &none);
    assert_eq!((l.shutdown, l.dropped), (None, Some(Dropped::NoPoweroff)), "dropped before any warning");
    assert_eq!(Dropped::NoPoweroff.line(), "timer: shutdown dropped (no poweroff command)");
    assert_eq!(load(Some(&s.saved()), &L, T0, &CTX).shutdown, Some(s), "with a command it is kept");
}

#[test]
fn a_warning_waits_for_the_server_but_never_for_long() {
    let s = Duration::from_secs;
    assert!(warning_waits(true, false, s(0)), "the module is on and the name not held yet");
    assert!(warning_waits(true, false, s(9)));
    assert!(!warning_waits(true, false, SERVER_GRACE), "the grace is spent: warn anyway");
    assert!(!warning_waits(true, true, s(0)), "serving: warn now");
    assert!(!warning_waits(false, false, s(0)), "no notifications module: nothing to wait for");
}

#[test]
fn a_short_suspend_in_the_warning_minute_warns_again() {
    let end = T0 + 10 * MINUTE_MS;
    let warned = end - 60_000;
    let s = Shutdown { end, set: T0 };
    let ms = Duration::from_millis;
    // Slept 12 s at end - 0.1 s: the deadline planned for the end fires 0.1 s later on the
    // monotonic clock, the wall clock says end + 11.9 s. The monotonic time since the warning is
    // the minute; the wall time is 12 s more.
    let now = end + 11_900;
    let (_, w, due) = shutdown_step(s, Some(warned), ms(60_000), now, || false);
    assert_eq!(due, Some(ShutdownStep::Warn { at: now }), "never a power off right after the resume");
    assert_eq!(w, Some(now));
    // A 3 s sleep lands inside `end + 5 s`, where the wall clock alone would power off at once.
    let now = end + 3_000;
    assert!(matches!(shutdown_step(s, Some(warned), ms(60_000), now, || false).2, Some(ShutdownStep::Warn { .. })));
    // The same wake-up with no sleep (the deadline merely late): the two clocks agree.
    assert_eq!(shutdown_step(s, Some(warned), ms(63_000), now, || false).2, Some(ShutdownStep::PowerOff));
    // A second of drift between the clocks still counts as the same warning.
    assert_eq!(shutdown_step(s, Some(warned), ms(62_000), now, || false).2, Some(ShutdownStep::PowerOff));
    assert!(matches!(shutdown_step(s, Some(warned), ms(61_999), now, || false).2, Some(ShutdownStep::Warn { .. })));
}

#[test]
fn a_stepped_back_clock_leaves_no_wait_behind() {
    // A warning waits for the server (deferred), then the clock steps back: nothing is due, so the
    // wait is gone and no past grace deadline can be armed.
    let end = T0 + 10 * MINUTE_MS;
    let since = Some(Instant::now());
    let (_, _, due) = check(end, Some(end - 30_000), end - 600_000);
    assert!(!matches!(due, Some(ShutdownStep::Warn { .. })), "the clock is far from the end again");
    assert_eq!(deferral_after(since, matches!(due, Some(ShutdownStep::Warn { .. }))), None);
    // A warning still due keeps its wait.
    assert_eq!(deferral_after(since, true), since);
    assert_eq!(deferral_after(None, true), None);
}

/// The scenario: the laptop slept past the end, the locker came up on resume, and the user takes
/// more than a minute to unlock. The step that is due waits for the unlock, then the warning is
/// given fresh and the power off comes a minute after it, never before.
#[test]
fn a_locked_session_is_never_warned_or_powered_off_until_it_unlocks() {
    let end = T0 + 10 * MINUTE_MS;
    let s = Shutdown { end, set: T0 };
    // The warning is due and the session is locked: nothing is given, the end is not moved.
    let late = end + 3_600_000;
    assert_eq!(check_locked(end, None, late, true), (Some(s), None, None));
    // Still locked two minutes on, whatever the warning's minute would have been: nothing again.
    assert_eq!(check_locked(end, None, late + 2 * MINUTE_MS, true), (Some(s), None, None));
    // The power off is due (warned before the lock, its minute up) and the session locked since:
    // it does not run, and the warning given before the lock no longer counts.
    assert_eq!(check_locked(end, Some(end - 30_000), end, true), (Some(s), None, None));
    // Unlocked at last, long after the end: the warning first, with a fresh minute.
    let unlocked = late + 5 * MINUTE_MS;
    let (after, warned, due) = check_locked(end, None, unlocked, false);
    assert_eq!(due, Some(ShutdownStep::Warn { at: unlocked }));
    assert_eq!((after, warned), (Some(Shutdown { end: unlocked + WARN_MS, set: T0 }), Some(unlocked)));
    // The minute after that warning, the session still unlocked: it powers off.
    assert_eq!(check_locked(unlocked + WARN_MS, warned, unlocked + WARN_MS, false).2, Some(ShutdownStep::PowerOff));
}

/// The lookup reads `/proc`: it is made when a step is due or a warning's minute runs, and never
/// otherwise.
#[test]
fn the_lock_is_looked_at_only_when_a_step_is_due_or_a_warning_is_in_force() {
    use std::cell::Cell;
    let end = T0 + 10 * MINUTE_MS;
    let asked = Cell::new(0);
    let look = || {
        asked.set(asked.get() + 1);
        false
    };
    let s = Shutdown { end, set: T0 };
    // Not warned and nothing due (the warning is minutes away): no lookup.
    assert_eq!(shutdown_step(s, None, Duration::ZERO, T0, look).2, None);
    assert_eq!(asked.get(), 0, "at rest, nothing is read");
    // Warned, its minute running: one look each time the wiring asks (every few seconds).
    assert_eq!(shutdown_step(s, Some(end - 30_000), Duration::from_secs(10), end - 20_000, look).2, None);
    assert_eq!(asked.get(), 1, "the warning's minute is looked at");
    // The warning, then the power off: one lookup each.
    assert!(shutdown_step(s, None, Duration::ZERO, end - 30_000, look).2.is_some());
    assert_eq!(asked.get(), 2);
    assert_eq!(shutdown_step(s, Some(end - 30_000), Duration::from_secs(30), end, look).2, Some(ShutdownStep::PowerOff));
    assert_eq!(asked.get(), 3);
}

/// A lock that starts and ends inside the warning's minute: warned at T, locked at T+5 s, unlocked
/// at T+58 s. The lock is seen (a look in the minute), the warning stops counting, and the unlock
/// finds a fresh whole minute, never the two seconds left of the first.
#[test]
fn a_lock_inside_the_warning_minute_gives_a_fresh_minute_at_the_unlock() {
    let warned_at = T0 + 600_000;
    let s = Shutdown { end: warned_at + WARN_MS, set: T0 };
    // Locked five seconds in: held, and the warning is voided.
    let (after, warned, due) = check_locked(s.end, Some(warned_at), warned_at + 5_000, true);
    assert_eq!((after, warned, due), (Some(s), None, None));
    // Unlocked at T+58 s, where the first minute has two seconds left: warned again, a whole minute.
    let now = warned_at + 58_000;
    let (after, warned, due) = check_locked(s.end, warned, now, false);
    assert_eq!(due, Some(ShutdownStep::Warn { at: now }));
    assert_eq!((after, warned), (Some(Shutdown { end: now + WARN_MS, set: T0 }), Some(now)));
    // Never locked: the same minute runs to its power off.
    assert_eq!(check_locked(s.end, Some(warned_at), s.end, false).2, Some(ShutdownStep::PowerOff));
}

/// The deadline of a shutdown at `end`, at `now` (not warned unless `warned`), the session last
/// seen locked at `seen`, from the instant `mono`.
fn at_for(end: u64, warned: Option<u64>, now: u64, mono: Instant, seen: Option<Instant>) -> Option<Instant> {
    let elapsed = Duration::from_millis(warned.map_or(0, |w| now.saturating_sub(w)));
    shutdown_at(Some(Shutdown { end, set: T0 }), warned, elapsed, now, mono, seen, None)
}

/// A held step is looked at again within a minute of the last real look, whatever the checks in
/// between answered from the memo: they each move the deadline a minute on, and the clock's tick
/// lands anywhere in the first half minute, so without a cap the unlock went unseen for up to 90 s.
#[test]
fn a_held_step_is_looked_at_again_a_minute_after_the_last_real_look() {
    let mono = Instant::now() + Duration::from_secs(1000); // a base far from boot: `mono - secs(120)` below never underflows
    let end = T0 + 10 * MINUTE_MS;
    let now = end + 3_600_000; // the warning is due, held: it would come a minute from now
    let secs = Duration::from_secs;
    // The last real look 25 s ago, a check answered from the memo just now: it asks a minute on
    // (85 s after the look), the cap brings it to a minute after the look.
    let seen = mono.checked_sub(secs(25)).unwrap();
    assert_eq!(at_for(end, None, now, mono, Some(seen)), Some(seen + secs(60)));
    // Not held (no lock seen): the minute from now, uncapped.
    assert_eq!(at_for(end, None, now, mono, None), Some(mono + secs(60)));
    // A look already further than a minute back is due at once, never in the past.
    assert_eq!(at_for(end, None, now, mono, Some(mono.checked_sub(secs(120)).unwrap())), Some(mono));
}

/// The wall clock steps back, far before the warning, while a step is held: nothing is due and no
/// look is made, so the stale `seen` must not cap the deadline (it would name a past instant that
/// no check could answer, and the deadline would spin). The bookkeeping lets go at that check.
#[test]
fn a_clock_stepped_back_while_held_neither_caps_nor_keeps_the_hold() {
    let mono = Instant::now() + Duration::from_secs(1000); // never underflows below
    let end = T0 + 10 * MINUTE_MS;
    let back = end - 5 * MINUTE_MS;
    let seen = mono.checked_sub(Duration::from_secs(50)).unwrap();
    // Nothing due: the deadline is the chip's next minute, not the stale look's minute (10 s on).
    assert_eq!(at_for(end, None, back, mono, Some(seen)), Some(mono + Duration::from_millis(MINUTE_MS)));
    // The check that follows made no look: the hold is let go, without a line.
    assert_eq!(hold_after(None, false, true, Some(seen), mono), Hold { held: false, seen: None, line: None });
}

/// The bookkeeping the check keeps: the first locked look says so and stamps the time, one answered
/// from the memo keeps the stamp, the unlock says so once.
#[test]
fn the_lock_bookkeeping_follows_the_looks() {
    let t = Instant::now();
    let earlier = t.checked_sub(Duration::from_secs(20)).unwrap();
    let waits = Some("timer: shutdown waits for the unlock");
    assert_eq!(hold_after(Some(true), false, false, None, t), Hold { held: true, seen: Some(t), line: waits });
    assert_eq!(hold_after(Some(true), false, true, Some(earlier), t), Hold { held: true, seen: Some(t), line: None });
    assert_eq!(hold_after(Some(true), true, true, Some(earlier), t), Hold { held: true, seen: Some(earlier), line: None });
    let goes = Some("timer: shutdown goes on after the unlock");
    assert_eq!(hold_after(Some(false), false, true, Some(earlier), t), Hold { held: false, seen: None, line: goes });
    assert_eq!(hold_after(Some(false), false, false, None, t), Hold { held: false, seen: None, line: None });
}

/// The warning's minute is looked at every `LOCK_SAMPLE_MS`, the lock not being held: unchanged.
#[test]
fn the_warning_minute_is_still_sampled_every_few_seconds() {
    let mono = Instant::now();
    let end = T0 + 10 * MINUTE_MS;
    let warned = end - 30_000;
    assert_eq!(at_for(end, Some(warned), warned + 10_000, mono, None), Some(mono + Duration::from_millis(LOCK_SAMPLE_MS)));
    // And the server's grace still wins when it is nearer.
    let grace = mono + Duration::from_secs(2);
    let s = Some(Shutdown { end, set: T0 });
    assert_eq!(shutdown_at(s, None, Duration::ZERO, T0, mono, None, Some(grace)), Some(grace));
    assert_eq!(shutdown_at(None, None, Duration::ZERO, T0, mono, None, Some(grace)), None, "no shutdown, no grace");
}

#[test]
fn a_peers_entry_carrying_the_old_warning_id_never_cancels_the_power_off() {
    use alpheus_config::notify::notifications_config::NotificationsConfig;

    use alpheus_notify::notify::center::Center;
    use alpheus_vocab::notify::incoming::Incoming;
    use std::time::Instant;
    let now = Instant::now();
    let mut c = Center::new(&NotificationsConfig { history: 0, ..NotificationsConfig::default() }, false);
    let id = c.notify_exempt(shutdown::warning(), now, 0);
    let mut t = TimerApp::new(&alpheus_config::bar::bar_config::BarConfig::default());
    t.warn_id = Some(id);
    assert!(t.warning_clicked(id, c.is_own(id)), "the shell's own warning is its Cancel");
    // The warning leaves (history 0: a dismissal drops it), the id is free; a peer takes it.
    c.close(id, CloseReason::Dismissed, now);
    let peer = Incoming { replaces_id: id, ..shutdown::warning() };
    assert_eq!(c.notify_from(peer, now, 0), id, "the peer got the free id");
    assert!(!t.warning_clicked(id, c.is_own(id)), "a peer's entry is never the warning");
    assert_eq!(t.warn_id, None, "the warning forgot its id");
}

#[test]
fn the_warning_has_held_no_time_until_it_was_given() {
    let mut t = TimerApp::new(&alpheus_config::bar::bar_config::BarConfig::default());
    assert_eq!(t.warned_elapsed(), Duration::ZERO, "no warning, nothing held");
    t.warned_mono = Instant::now().checked_sub(Duration::from_secs(5));
    assert!(t.warned_elapsed() >= Duration::from_secs(5), "the monotonic time since the warning");
}

#[test]
fn a_power_off_nobody_can_hear_is_released_and_not_kept() {
    let fake = FakeExecutor::new();
    fake.watch_ok("systemctl", None);
    let child = spawn_poweroff(&fake, &["systemctl".to_string(), "poweroff".to_string()]).unwrap_or_else(|_| panic!("it starts"));
    let mut t = TimerApp::new(&alpheus_config::bar::bar_config::BarConfig::default());
    t.shutdown_watch(None, child);
    assert!(t.poweroff.is_none(), "no loop, no watch, nothing kept");
    let children = fake.children();
    assert!(children[0].released() && !children[0].killed(), "let run on, never killed");
}

/// The popup's state alone: a timer app with no daemon, which key or press answers what.
mod popup_leaf {
    use super::*;
    use alpheus_bar::input::button::Button;
    use alpheus_bar::input::popup_pointer::PopupPointer;
    use alpheus_surface::keys::key::Key;

    fn app() -> TimerApp {
        TimerApp::new(&alpheus_config::bar::bar_config::BarConfig::default())
    }

    #[test]
    fn nothing_is_held_while_closed() {
        let mut t = app();
        assert!(t.rows(T0).is_none());
        assert_eq!(t.key(Key::Escape, false), TimerAction::Nothing);
        assert_eq!(t.pointer(Some((0, 0)), PopupPointer::Press(Button::Left)), TimerAction::Nothing);
    }

    #[test]
    fn an_open_popup_answers_escape_and_a_press_off_every_cell_does_nothing() {
        let mut t = app();
        assert!(!t.open_popup(T0).rows.is_empty());
        assert_eq!(t.key(Key::Escape, false), TimerAction::Close);
        assert_eq!(t.pointer(None, PopupPointer::Press(Button::Left)), TimerAction::Nothing);
        assert_eq!(t.pointer(Some((0, 0)), PopupPointer::Leave), TimerAction::Nothing);
    }

    #[test]
    fn a_named_countdown_that_ends_says_its_name() {
        let mut t = app();
        let start = Change::Countdown(MINUTE_MS);
        // The two steps `timer_do` takes for a change: the model, then the name.
        let step = |t: &mut TimerApp, change, name: Option<&str>| {
            let (_, _, after) = change_step(t.model, change, &t.lengths, T0);
            t.model = after;
            t.carry_name(change, &after, name.map(str::to_string));
        };
        step(&mut t, start, Some("tea"));
        // A change that keeps the countdown keeps its name.
        step(&mut t, Change::Toggle, None);
        step(&mut t, Change::Toggle, None);
        let (_, end, _) = change_step(t.model, Change::Seen, &t.lengths, T0 + 2 * MINUTE_MS);
        let notice = t.notice(end.expect("the countdown ended")).expect("an end is announced");
        assert!(notice.body.starts_with("tea \u{b7} "), "{:?}", notice.body);
    }

    #[test]
    fn the_popup_shows_the_countdowns_name() {
        let mut t = app();
        t.model = Model::Countdown { run: Run::Running(T0 + MINUTE_MS), total: MINUTE_MS };
        t.label = Some("tea".into());
        let rows = t.open_popup(T0);
        assert!(rows.rows[0].text().contains("tea"), "{:?}", rows.rows[0].text());
    }

    #[test]
    fn closing_keeps_the_row_length_and_sees_the_end_it_showed() {
        let mut t = app();
        t.open_popup(T0);
        t.popup.as_mut().unwrap().minutes = 7;
        t.model = Model::Idle { done: true };
        assert_eq!(t.closed(), Some(Change::Seen), "the end the popup showed is seen");
        assert_eq!((t.minutes, t.popup.is_none()), (7, true), "kept for the session, the popup dropped");
        t.model = IDLE;
        assert_eq!(t.closed(), None);
    }
}
