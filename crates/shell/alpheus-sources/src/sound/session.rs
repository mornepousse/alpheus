//! Sound: the supervised `pw-dump -m -N -R` child, read on this source's thread.
//!
//! It is `pw-dump -m -N -R`, a child process read on this source's thread
//! (silent at rest: PipeWire only writes on a change). Supervised like the
//! compositor: "–" then a restart with a growing delay when it exits; killed
//! with the thread that launched it (PDEATHSIG) and at the end of every
//! session (its stream dropped).
//!
//! Never:
//! - start a second command: this child is the only one the daemon keeps running
//!   (`the_only_stream_is_pw_dump_monitor`), and it is killed with the thread that started it and
//!   at the end of the session;
//! - write to PipeWire: the panel's and the bar's changes go through `wpctl`, from the executor;
//! - keep what no module needs: the graph is built for the privacy indicators only, and the sink
//!   list is published while the quick panel is open (docs/decisions.md, "The quick panel reads the
//!   sink list through a shared tap").
//!
//! See: docs/features/bar.md (the sound module), docs/features/privacy.md (the graph),
//! docs/features/quick-settings.md (the sinks and the headset row), docs/features/osd.md.

use crate::sound::pipewire;
use crate::sound::pipewire::scope::Scope;
use crate::sound::pipewire::tap::SoundTap;
use crate::sound::sound_state::SoundState;
use crate::supervise::backoff::Backoff;
use crate::supervise::source::spawn_source_with;
use alpheus_base::log::write as log;
use alpheus_common::exec::error::ExecError;
use alpheus_common::exec::executor::Executor;
use alpheus_paint::memory::release_memory;
use std::io;
use std::sync::Arc;
use std::time::Duration;

/// The longest wait between two `pw-dump` starts: without PipeWire every attempt fails, and it
/// may stay absent for the whole session.
const RETRY_CAP: Duration = Duration::from_secs(5 * 60);

fn backoff() -> Backoff {
    Backoff::with_cap(RETRY_CAP)
}

/// The only command the daemon keeps running (tests/guardrails.rs).
/// `-R`: compact output (pretty-printing is otherwise on by default, even
/// with `-N`) — fewer bytes over the pipe; `pipewire::follow` reads it by
/// structure, not by line, so this changes nothing there.
pub const COMMAND: [&str; 4] = ["pw-dump", "-m", "-N", "-R"];

pub fn session(exec: &dyn Executor, scope: Scope, tap: &SoundTap, publish: &mut dyn FnMut(SoundState) -> bool) -> io::Result<()> {
    let output = exec.stream(COMMAND[0], &COMMAND[1..]).map_err(|e| match e {
        ExecError::NotFound => io::Error::new(io::ErrorKind::NotFound, "pw-dump not found"),
        e => io::Error::other(format!("pw-dump: {e:?}")),
    })?;
    let mut first = true;
    pipewire::follow::follow_tapped(output, scope, tap, &mut |s| {
        let go_on = publish(s);
        if std::mem::take(&mut first) {
            // The initial dump (≈ 600 KB) is parsed and dropped by now:
            // hand its pages back (startup budget, 15 MB).
            release_memory();
        }
        go_on
    })
}

/// Starts the sound source in its thread (`sound`), for the whole session. `scope`: what is read
/// of it when the quick panel is closed (the OSD's needs, or the bar's alone), so a change nobody
/// draws publishes nothing; `tap`: shared with the loop, which opens and closes the panel's scope.
pub fn start(exec: Arc<dyn Executor>, scope: Scope, tap: Arc<SoundTap>, send: impl Fn(Option<SoundState>) -> bool + Send + 'static) {
    if let Err(e) = spawn_source_with("sound", backoff(), move |p| session(exec.as_ref(), scope, &tap, p), send) {
        log(&format!("sound thread: {word}", word = alpheus_base::log::error_word(&e)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::supervise::source::{supervise, supervise_with};
    use alpheus_common::exec::fake::FakeExecutor;
    use alpheus_ipc::backends::sound::volume::Volume;
    use std::cell::RefCell;
    use std::time::Instant;

    const INITIAL: &str = include_str!("../../tests/fixtures/pw-dump-initial.json");
    const DELTAS: &str = include_str!("../../tests/fixtures/pw-dump-deltas.json");

    #[test]
    fn session_reads_pw_dump_through_the_executor() {
        let fake = FakeExecutor::new();
        fake.stream_ok("pw-dump -m -N -R", INITIAL.as_bytes());
        let mut seen = Vec::new();
        let r = session(&fake, Scope::Osd, &SoundTap::default(), &mut |s| {
            seen.push(s);
            true
        });
        assert_eq!(r.unwrap_err().kind(), io::ErrorKind::UnexpectedEof, "pw-dump ending is an outage");
        assert_eq!(seen.iter().map(|s| s.sink).collect::<Vec<_>>(), [Some(Volume { percent: 84, muted: false })]);
        assert_eq!(fake.calls(), ["pw-dump -m -N -R"]);
    }

    /// `INITIAL` alone holds a single array, so `follow` hits EOF after one
    /// publication whatever `go_on` is; the deltas make the difference.
    /// Bites on `let _ = go_on; false` in `session`'s wrapper closure.
    #[test]
    fn session_follows_every_delta_through_to_the_end() {
        let fake = FakeExecutor::new();
        fake.stream_ok("pw-dump -m -N -R", format!("{INITIAL}{DELTAS}").as_bytes());
        let mut seen = Vec::new();
        let r = session(&fake, Scope::Osd, &SoundTap::default(), &mut |s| {
            seen.push(s.sink.map(|v| v.percent));
            true
        });
        assert_eq!(r.unwrap_err().kind(), io::ErrorKind::UnexpectedEof);
        assert_eq!(seen, [Some(84), Some(90), Some(90), Some(94), None, Some(90)], "every delta published, not just the initial dump");
    }

    #[test]
    fn missing_pw_dump_is_an_outage() {
        let fake = FakeExecutor::new();
        assert_eq!(session(&fake, Scope::Osd, &SoundTap::default(), &mut |_| true).unwrap_err().kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn pw_dump_exit_dash_then_restart() {
        let fake = FakeExecutor::new();
        fake.stream_ok("pw-dump -m -N -R", INITIAL.as_bytes());
        let sends = RefCell::new(Vec::new());
        let delays = RefCell::new(Vec::new());
        supervise(
            |p| session(&fake, Scope::Osd, &SoundTap::default(), p),
            |s: Option<SoundState>| {
                let mut v = sends.borrow_mut();
                v.push(s.map(|s| s.sink.map(|v| v.percent)));
                v.len() < 6
            },
            |d| delays.borrow_mut().push(d.as_secs()),
            Instant::now,
            |_| {},
        );
        assert_eq!(*sends.borrow(), [Some(Some(84)), None, Some(Some(84)), None, Some(Some(84)), None], "\"–\" between two runs");
        assert_eq!(*delays.borrow(), [1, 2], "the initial dump alone is not a success: the delay grows");
    }

    /// Without PipeWire the retries grow to one every 5 minutes, not one every 30 s.
    #[test]
    fn an_absent_pw_dump_backs_off_to_5_minutes_and_stays_there() {
        let fake = FakeExecutor::new();
        let delays = RefCell::new(Vec::new());
        supervise_with(
            backoff(),
            |p| session(&fake, Scope::Osd, &SoundTap::default(), p),
            |_: Option<SoundState>| delays.borrow().len() < 11,
            |d| delays.borrow_mut().push(d.as_secs()),
            Instant::now,
            |_| {},
        );
        assert_eq!(*delays.borrow(), [1, 2, 4, 8, 16, 32, 64, 128, 256, 300, 300]);
    }
}
