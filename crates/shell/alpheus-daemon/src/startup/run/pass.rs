//! The loop's passes: `main_loop` dispatches until a stop, a restart or the end of the session.

use super::{Ending, exit_code};
use crate::features::captures::SelectOut;
use crate::startup::feed::after_dispatch;
use crate::startup::windows_feed::after_dispatch_windows;
use crate::wayland::App;
use alpheus_base::log::write as log;
use smithay_client_toolkit::reexports::calloop::EventLoop;
use smithay_client_toolkit::reexports::client::QueueHandle;
use std::io;
use std::time::Duration;

/// The idle rounds in a row that skip the wait, so a callback that keeps queueing itself cannot
/// spin the loop.
pub(super) const MAX_IDLE_SPINS: u8 = 8;

/// The Wayland connection closed gently (EPIPE on write, ECONNRESET on read
/// — the socket closing), rather than with a real protocol error. That is
/// what BOTH a clean end of session (log out, compositor restart — the
/// Hyprland signature changes) AND a crashing compositor
/// produce: nothing, on the client side, tells the two apart. The daemon
/// never reconnects on its own in either case (it's the session, through
/// the compositor's startup file, that relaunches it): treating them the same
/// way, as an ordinary end of session, keeps an external supervisor from
/// reading an ordinary restart or logout as a sign of failure.
///
/// `calloop` sometimes nests a source's error inside another (seen in practice: an `OtherError`
/// wrapping the original `IoError`), so the real system error is not always first in the chain. It
/// is looked for by following `source()` all the way down, not only at the top.
pub(super) fn end_of_session(e: &(dyn std::error::Error + 'static)) -> bool {
    let mut current = Some(e);
    while let Some(error) = current {
        if let Some(io) = error.downcast_ref::<io::Error>()
            && matches!(io.kind(), io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset)
        {
            return true;
        }
        current = error.source();
    }
    false
}

/// Whether the loop goes on: no stop was asked and no change asked the daemon to start again.
pub(super) fn keeps_running(stop: bool, settings: &crate::features::settings::SettingsApp) -> bool {
    !stop && !settings.restart
}

/// How `run` ends: a failed loop is an exit code for the supervisor, a requested restart is the
/// daemon starting itself again, unless a stop was asked or the session ended meanwhile.
pub(super) fn ending(dispatch_failure: bool, restart: bool, stopped: bool) -> Ending {
    if restart && !dispatch_failure && !stopped { Ending::Restart } else { Ending::Exit(exit_code(dispatch_failure)) }
}

/// How long the next dispatch may wait: not at all while an idle callback is queued (calloop runs
/// only the idles queued before its `dispatch_idles`, and a blocking `dispatch(None)` would leave
/// one queued by the last pass until the next event), at most `MAX_IDLE_SPINS` times in a row.
pub(super) fn dispatch_timeout(idle_queued: bool, spins: &mut u8) -> Option<Duration> {
    if idle_queued && *spins < MAX_IDLE_SPINS {
        *spins += 1;
        Some(Duration::ZERO)
    } else {
        *spins = 0;
        None
    }
}

/// Dispatches until a stop or a restart is asked, or the loop fails: whether it failed, and whether
/// the session ended.
pub(super) fn main_loop(state: &mut App, event_loop: &mut EventLoop<'static, App>, qh: &QueueHandle<App>) -> (bool, bool) {
    let mut dispatch_failure = false;
    let mut session_ended = false;
    let mut spins = 0;
    while keeps_running(state.stop, &state.settings) {
        if let Err(e) = event_loop.dispatch(dispatch_timeout(state.bus.idle_queued(), &mut spins), state) {
            if end_of_session(&e) {
                log(&format!("end of session: {word}", word = alpheus_base::log::error_word(&e)));
                session_ended = true;
            } else {
                log(&format!("loop: {word}", word = alpheus_base::log::error_word(&e)));
                dispatch_failure = true;
            }
            break;
        }
        after_dispatch(state);
        after_dispatch_windows(state);
        // The deferred draws first: a draw that panics has its fail path seen by this pass's keyboard request.
        // A launcher draw that found both buffers busy, done now if one was released.
        state.launcher_guarded("deferred draw", |app| {
            if app.launcher.as_ref().is_some_and(|o| o.redraw_due()) {
                app.launcher_redraw();
            }
        });
        state.notes_guarded("deferred draw", |app| app.notes.after_dispatch(&mut app.fonts, &app.roles, app.bar.config.height));
        state.select_guarded("deferred draw", |app| {
            app.select.after_dispatch(&mut app.fonts, &app.roles, app.bar.config.height);
            SelectOut::Nothing
        });
        state.pick_guarded("deferred draw", |app| app.pick.after_dispatch(&mut app.fonts, &app.roles, app.bar.config.height));
        state.notify_pass();
        // The asks of the pass, the keyboard's request, the paint; then the answers owners read themselves.
        drop(crate::shell::host::settle(state, App::route_answers));
        // What the settle itself changed (a panel it opened, a bubble it acted on): one more pass,
        // not the next event's.
        state.notify_pass();
        // Outside the dispatch: a released keyboard's last reference (`retired`).
        state.popup.drain_retired();
        // After the whole batch (so any `output_destroyed` paired with a
        // `closed` of this same batch has already run): places the bar
        // back on outputs `closed` marked for restoration and that are
        // still known now (see `App::restore_pending`'s doc).
        state.restore_pending(qh);
    }
    (dispatch_failure, session_ended)
}
