//! The screen recording on the daemon: the recorder started on the capture's output.
//!
//! Its ending is judged and noticed, and the daemon's stop acts on it and on an open tool.

use super::{Child, RECORD_JOB, RecordRun, user_folder};
use crate::wayland::App;
use alpheus_base::log::write as log;
use alpheus_base::sys::clock::LocalTime;
use alpheus_captures::output::paths::{geometry, video_name, videos_dir};
use alpheus_captures::output::record::{LIVE, Recording, STOP_LIMIT};
use alpheus_captures::pixels::rect::Rect;
use alpheus_captures::steps::finish::Finish;
use alpheus_captures::steps::notice::notice;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

impl App {
    /// Starts the recorder on the capture's output: the area (logical pixels), or the whole output,
    /// as `x,y wxh` in the compositor's layout, into a free dated name of the videos folder. The
    /// recorder is a watched child: `stop` interrupts it, its pidfd says when it ended. While it
    /// runs the privacy screen glyph is lit and the shutdown waits for it.
    pub(super) fn capture_record(&mut self, area: Option<Rect>) {
        let output = self.capture.output.take();
        self.capture.area = None;
        let info = output.as_ref().and_then(|o| self.outputs.info(o));
        let origin = info.as_ref().and_then(|i| i.logical_position);
        let size = info.as_ref().and_then(|i| i.logical_size);
        let (Some(origin), Some((width, height))) = (origin, size) else {
            log("capture: recording could not start (no output)");
            return self.capture_recording_notify(Finish::RecordFailed);
        };
        let whole = Rect { x: 0, y: 0, width: width.max(0) as u32, height: height.max(0) as u32 };
        let geometry = geometry(origin, area.unwrap_or(whole));
        let home = std::env::var_os("HOME").map(PathBuf::from).filter(|p| p.is_absolute());
        let Some(dir) = videos_dir(user_folder("XDG_VIDEOS_DIR").as_deref(), home.as_deref()) else {
            log("capture: recording could not start (no folder)");
            return self.capture_recording_notify(Finish::RecordFailed);
        };
        let name = video_name(&LocalTime::now().0);
        let template = self.bar.config.captures.record.clone();
        let Some(recording) = Recording::start(self.exec.as_ref(), template.as_ref(), &geometry, &dir, &name) else {
            log("capture: recording could not start");
            return self.capture_recording_notify(Finish::RecordFailed);
        };
        let Some(watch) = self.capture_watch(recording.exit_fd(), Child::Recorder) else {
            log("capture: recording could not be watched");
            // Dropped, the recorder is killed: what it wrote so far is judged as any ending.
            let finish = recording.finish(None);
            return self.capture_recording_notify(finish);
        };
        self.capture.recording = Some(RecordRun { recording, watch: Some(watch) });
        LIVE.store(true, Ordering::SeqCst);
        self.capture_privacy(true);
        log("capture: recording started");
    }

    /// The recorder ended with `exit`: the recording is judged by its file, the privacy glyph goes
    /// off, the notice says how it ended.
    pub(super) fn capture_recording_end(&mut self, exit: Option<i32>) {
        let Some(run) = self.capture.recording.take() else { return };
        let finish = run.recording.finish(exit);
        self.capture_recording_notify(finish);
    }

    /// The recording is over (or never started): not live any more, one log word, the notice.
    pub(super) fn capture_recording_notify(&mut self, finish: Finish) {
        LIVE.store(false, Ordering::SeqCst);
        self.capture_privacy(false);
        match &finish {
            Finish::Recorded(_) => log("capture: recording saved"),
            _ => log("capture: recording failed"),
        }
        if let Some(n) = notice(&finish, RECORD_JOB) {
            self.capture_notify(n);
        }
    }

    /// The daemon stops (`startup/run/mod.rs`, before the executor's commands are killed): a tool still open
    /// is closed with its files; a recording gets SIGINT and at most `STOP_LIMIT` to finish its
    /// file, and its ending is logged, never notified (docs/decisions.md, "Recording is the external
    /// tool's, driven and stopped by alpheus").
    pub(crate) fn capture_shutdown(&mut self) {
        self.capture_guarded("shutdown", App::capture_end_all);
    }

    /// `capture_shutdown`'s work, guarded there: a panic in it must not turn a stop into a crash.
    fn capture_end_all(&mut self) {
        if let Some(run) = self.capture.tool.take() {
            self.capture_unwatch(run.watch);
            drop(run.child);
            run.files.remove();
            log("capture: tool closed (shutdown)");
        }
        if let Some(run) = self.capture.recording.take() {
            self.capture_unwatch(run.watch);
            let ending = run.recording.end_at_shutdown(STOP_LIMIT);
            LIVE.store(false, Ordering::SeqCst);
            self.capture_privacy(false);
            // No notice: it would go through alpheus's own notification server, which stops with the
            // daemon, so nobody would see it. The log word is the ending.
            match ending {
                Some(Finish::Recorded(_)) => log("capture: recording saved (daemon stopping)"),
                Some(_) => log("capture: recording failed (daemon stopping)"),
                // Still running at the limit: let go, never killed, so its ending is not known.
                None => log("capture: recording not confirmed (daemon stopping)"),
            }
        }
    }
}
