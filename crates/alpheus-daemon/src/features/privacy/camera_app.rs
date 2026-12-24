//! The camera devices' wiring on the bar: the watch on the event loop, the debounce and the scan.
//!
//! Never: name a process or a pid in a log line, be started without `privacy` in `modules`, or start a
//!   thread, a process or a command.
//! See: docs/features/privacy.md, docs/decisions.md ("The camera scan runs on the event loop")

use crate::wayland::App;
use alpheus_base::log::write as log;
use alpheus_status::privacy::camera::camera_watch::CameraWatch;
use alpheus_status::privacy::camera::{scan, scan_deadline};
use alpheus_surface::deadline::DeadlineTimer;
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::{Interest, LoopHandle, Mode as Trigger, PostAction};
use std::path::Path;
use std::time::Instant;

/// The camera feature's state, one field of `App`.
pub(crate) struct Camera {
    /// The camera devices' inotify watch. None without `privacy`, or when `dev_dir` cannot be watched.
    pub(crate) watch: Option<CameraWatch>,
    /// The (`dev_dir`, `proc_dir`) the camera scan reads; set with the watch.
    pub(crate) roots: Option<(std::path::PathBuf, std::path::PathBuf)>,
    /// The camera scan's debounce: armed only after a device event, for `SCAN_DEBOUNCE` (or less,
    /// when the burst's cap comes first).
    pub(crate) timer: DeadlineTimer,
    /// The first trigger of the burst waiting for its scan, from which the debounce's cap counts;
    /// cleared by the scan.
    pub(crate) burst: Option<Instant>,
    /// Whether the line saying a scan bound was reached has been logged (it is logged once per
    /// daemon).
    pub(crate) bound_logged: bool,
}

impl Camera {
    /// Nothing watched, nothing pending. It is written out rather than derived so that the guardrail
    /// that lists every timer the daemon builds still counts this one.
    pub(crate) fn new() -> Camera {
        Camera { watch: None, roots: None, timer: DeadlineTimer::new(), burst: None, bound_logged: false }
    }

    /// The inotify fd is readable: it is drained, and if a record asks for a scan the debounce moves
    /// back (never past the burst's cap). `fire` is the callback the debounce's timer gets.
    pub(crate) fn readable<D: 'static>(&mut self, handle: Option<&LoopHandle<'static, D>>, fire: fn(&mut D, Instant)) {
        let Some(watch) = self.watch.as_mut() else { return };
        if !watch.drain() {
            return;
        }
        if let Some(handle) = handle {
            let now = Instant::now();
            // `get_or_insert` keeps the burst's first trigger if there is one, and records `now` if
            // this is the first.
            let first = *self.burst.get_or_insert(now);
            self.timer.sync(handle, Some(scan_deadline(first, now)), fire);
        }
    }
}

/// What follows a scan that was given to the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AfterScan {
    /// What is shown changed: the bar, the popup and the off-delay's timer follow.
    Changed,
    /// Nothing shown changed, but a pending off may have appeared, and that arms the off-delay's
    /// timer (the indicators' own, `PrivacyApp`'s): so only that timer is synced.
    SyncOffDelay,
}

pub(crate) fn after_scan(changed: bool) -> AfterScan {
    if changed { AfterScan::Changed } else { AfterScan::SyncOffDelay }
}

fn euid() -> u32 {
    // SAFETY: geteuid(2) cannot fail.
    unsafe { libc::geteuid() }
}

/// Watches the video devices and scans once. Without a watch (inotify unavailable, or `dev_dir`
/// cannot be watched) one line is logged and the PipeWire indicators work alone.
pub(crate) fn start(state: &mut App, handle: &LoopHandle<'static, App>, dev_dir: &Path, proc_dir: &Path) {
    let watch = match CameraWatch::start(dev_dir) {
        Ok(w) => w,
        Err(why) => {
            log(&format!("privacy: camera devices not watched ({why})"));
            return;
        }
    };
    log(&format!("privacy: watching {} video device(s)", watch.watched()));
    let fd = match watch.watch_fd() {
        Ok(fd) => fd,
        Err(e) => {
            log(&format!("privacy: camera devices not watched (inotify fd: {word})", word = alpheus_base::log::error_word(&e)));
            return;
        }
    };
    // Level-triggered: `drain` reads everything queued, so the fd is never left readable at rest.
    let inserted = handle.insert_source(Generic::new(fd, Interest::READ, Trigger::Level), |_, _, app: &mut App| {
        app.camera.readable(app.loop_handle.as_ref(), App::camera_tick);
        Ok(PostAction::Continue)
    });
    if inserted.is_err() {
        log("privacy: camera devices not watched (event loop refused the source)");
        return;
    }
    state.camera.watch = Some(watch);
    state.camera.roots = Some((dev_dir.to_path_buf(), proc_dir.to_path_buf()));
    state.camera_scan(Instant::now());
}

impl App {
    /// The debounce fired (the loop dropped its source): one scan.
    pub(crate) fn camera_tick(app: &mut App, now: Instant) {
        app.camera.timer.fired();
        app.camera.burst = None;
        app.camera_scan(now);
    }

    /// One scan of the processes, given to the model: a change redraws, and a scan that changed
    /// nothing shown still syncs the off-delay's timer, since a pending off arms it. A scan that
    /// found nobody holding a camera, just after an open whose holder has exited, lights nothing.
    fn camera_scan(&mut self, now: Instant) {
        let Some((dev_dir, proc_dir)) = self.camera.roots.clone() else { return };
        let found = scan(&proc_dir, &dev_dir, euid(), std::process::id());
        if found.bounded && !self.camera.bound_logged {
            self.camera.bound_logged = true;
            log("privacy: process scan bound reached; some processes skipped");
        }
        let changed = self.privacy.set_devices(found.camera, now);
        match after_scan(changed) {
            AfterScan::Changed => {
                let out = self.privacy.publish(&mut self.bar.privacy, self.popup.privacy_shown());
                self.map_privacy(out);
            }
            AfterScan::SyncOffDelay => self.privacy_timer_sync(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scan that changed nothing shown must still sync the off-delay (a pending off arms the indicators'
    /// off-delay timer); one that changed something redraws.
    #[test]
    fn an_unchanged_scan_still_syncs_the_off_delay() {
        assert_eq!(after_scan(true), AfterScan::Changed);
        assert_eq!(after_scan(false), AfterScan::SyncOffDelay);
    }

    /// A device event arms the debounce and starts the burst; a quiet fd arms nothing.
    #[test]
    fn a_device_event_arms_the_debounce_and_a_quiet_fd_does_not() {
        use alpheus_common::temp_path::TempPath;
        use smithay_client_toolkit::reexports::calloop::EventLoop;
        fn nothing(_: &mut (), _: Instant) {}
        let dev = TempPath::dir("camera-readable");
        std::fs::write(dev.join("video0"), b"").unwrap();
        let events: EventLoop<()> = EventLoop::try_new().unwrap();
        let mut camera = Camera::new();
        camera.watch = Some(CameraWatch::start(dev.as_ref()).unwrap());
        camera.readable(Some(&events.handle()), nothing);
        assert!(camera.burst.is_none() && !camera.timer.is_armed(), "no event, nothing armed");
        drop(std::fs::File::open(dev.join("video0")).unwrap());
        camera.readable(Some(&events.handle()), nothing);
        assert!(camera.burst.is_some() && camera.timer.is_armed(), "an open of the node arms the debounce");
    }
}
