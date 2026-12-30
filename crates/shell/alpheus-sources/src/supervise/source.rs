//! The supervision every source thread shares: the backoff, the guard that shows the outage, the
//! spawn. Nothing here names a source.

use crate::supervise::backoff::Backoff;
use alpheus_base::log::write as log;
use std::io;
use std::marker::PhantomData;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

/// Duration beyond which a session that published counts as a success, even
/// with no event after the initial state.
pub const STABLE_DURATION: Duration = Duration::from_secs(10);

/// If THIS thread ends in a panic — whatever its cause, even outside the
/// session watched by `supervise` (already protected by `catch_unwind`) —
/// publishes `None` ("–" shown) and logs it, rather than leaving the channel
/// open with nothing ever coming through again: the other end (`tx`), also
/// held by the main thread and the guard thread, stays alive as long as the
/// daemon runs; without this guard, the bar would stay frozen on its last
/// state instead of showing the outage.
pub struct SourceGuard<'a, T, F: Fn(Option<T>) -> bool> {
    pub name: &'static str,
    pub send: &'a F,
    pub value: PhantomData<fn(T)>,
}

/// Runs `session` (blocking, returns Err when the source goes down) as long as `send` accepts it, whatever it publishes
/// (compositor state, volume, system state…): publishes each state, publishes `None` ("–") on every outage, then waits
/// the backoff delay. `sleep`, `now` and `log` are injected: tests count delays and log lines in simulated time.
pub fn supervise<T>(
    session: impl FnMut(&mut dyn FnMut(T) -> bool) -> io::Result<()>,
    send: impl Fn(Option<T>) -> bool,
    sleep: impl FnMut(Duration),
    now: impl FnMut() -> Instant,
    log: impl FnMut(&str),
) {
    supervise_with(Backoff::new(), session, send, sleep, now, log);
}

/// [`supervise`] for a source that waits on its own `backoff`.
pub fn supervise_with<T>(
    mut backoff: Backoff,
    mut session: impl FnMut(&mut dyn FnMut(T) -> bool) -> io::Result<()>,
    send: impl Fn(Option<T>) -> bool,
    mut sleep: impl FnMut(Duration),
    mut now: impl FnMut() -> Instant,
    mut log: impl FnMut(&str),
) {
    let mut first = true;
    loop {
        let mut publications = 0u32;
        let mut closed = false;
        let start = now();
        // A bug in `session` (or in a library it calls) must neither bring
        // the whole daemon down, nor freeze the bar on its last state: a
        // panic is caught here and handled exactly like an `Err` would have
        // been ("–", growing delay, one log line), then the source is
        // retried on the next round. `publish` captures `publications`,
        // `closed` and `send` by reference: their state at the moment of a
        // panic is whatever it was before, consistent (plain integers and
        // booleans, never a half-set invariant).
        let result = catch_unwind(AssertUnwindSafe(|| {
            session(&mut |e| {
                publications += 1;
                let ok = send(Some(e));
                closed |= !ok;
                ok
            })
        }));
        // The payload is dropped unread: a panic's message can quote private text. Its thread and
        // place were logged by the daemon's panic hook when it happened (`log::install_panic_hook`).
        let mut panicked = false;
        let r: io::Result<()> = result.unwrap_or_else(|_| {
            panicked = true;
            Err(io::Error::other("panic"))
        });
        if closed {
            return; // the bar stops
        }
        // Success: at least one event from the stream after the initial
        // state (a second publication), or a session held for
        // STABLE_DURATION. A source that serves the initial state and then
        // immediately goes down thus backs off instead of looping at 1 s
        // (wakeups, a flickering bar, a flooded log).
        let elapsed = now().saturating_duration_since(start);
        let succeeded = publications >= 2 || (publications >= 1 && elapsed >= STABLE_DURATION);
        if succeeded {
            backoff.on_success();
        }
        if let Err(e) = r {
            // Logged on the first outage and after each recovery, not on
            // every attempt (up to 2,880 lines a day otherwise). The
            // "alpheus-demon:" prefix is NOT repeated here: it's the `log`
            // closure given by the caller that adds it, only once (see
            // `run`, further below); the tests pass a closure that doesn't
            // need it.
            if first || succeeded {
                log(&format!("source down: {}", if panicked { "panic" } else { alpheus_base::log::error_word(&e) }));
            }
        }
        first = false;
        if !send(None) {
            return;
        }
        sleep(backoff.next_delay());
    }
}

impl<T, F: Fn(Option<T>) -> bool> Drop for SourceGuard<'_, T, F> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            log(&format!("{} thread: panic, bar set to \"–\"", self.name));
            (self.send)(None);
        }
    }
}

/// Prefixes a source's log line with its name, e.g. `prefixed("compositor", "source down: refused")`
/// reads "compositor source down: refused": a single source can appear several times in the log
/// (compositor, sound, network…), so every line it writes must say which one it came from.
pub fn prefixed(name: &str, m: &str) -> String {
    format!("{name} {m}")
}

/// Starts a supervised source in its own thread, named `name`: its log lines
/// read `"<name> source down: …"`, a panic anywhere in it publishes "–".
pub fn spawn_source<T: Send + 'static>(
    name: &'static str,
    session: impl FnMut(&mut dyn FnMut(T) -> bool) -> io::Result<()> + Send + 'static,
    send: impl Fn(Option<T>) -> bool + Send + 'static,
) -> io::Result<()> {
    spawn_source_with(name, Backoff::new(), session, send)
}

/// [`spawn_source`] for a source that waits on its own `backoff`.
pub fn spawn_source_with<T: Send + 'static>(
    name: &'static str,
    backoff: Backoff,
    session: impl FnMut(&mut dyn FnMut(T) -> bool) -> io::Result<()> + Send + 'static,
    send: impl Fn(Option<T>) -> bool + Send + 'static,
) -> io::Result<()> {
    std::thread::Builder::new()
        .name(name.into())
        // A source thread only reads and publishes a small, bounded state: the default 8 MB stack
        // is overkill, and the smaller one serves the startup budget (only touched pages count
        // towards PSS, so the gain is modest, but real).
        .stack_size(256 * 1024)
        .spawn(move || {
            let _guard = SourceGuard { name, send: &send, value: PhantomData };
            supervise_with(backoff, session, &send, std::thread::sleep, Instant::now, |m| log(&prefixed(name, m)));
        })
        .map(|_| ())
}
