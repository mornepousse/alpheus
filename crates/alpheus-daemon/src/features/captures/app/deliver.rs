//! A capture's result handed on: the colour's value, or the frame given to the worker thread.
//!
//! The ending's log word and notice are here too.

use super::{Mail, tool_of, user_folder};
use crate::features::captures::capture_mail::CaptureMail;
use crate::features::captures::screencopy::transform::transform_of;
use crate::features::notify::Posting;
use crate::wayland::App;
use alpheus_base::log::write as log;
use alpheus_base::sys::clock::LocalTime;
use alpheus_captures::output::deliver::{Work, remove_unrun, run};
use alpheus_captures::output::delivery::Delivery;
use alpheus_captures::output::paths::{file_name, save_dir};
use alpheus_captures::output::tool_files::ToolFiles;
use alpheus_captures::pick::value::value_text;
use alpheus_captures::pixels::frame::Frame;
use alpheus_captures::pixels::frame::buffer_area;
use alpheus_captures::pixels::transform::Transform;
use alpheus_captures::steps::finish::Finish;
use alpheus_captures::steps::notice::notice;
use alpheus_common::paths;
use alpheus_common::theme::rgb::Rgb;
use alpheus_config::launcher::launcher_config::read_config;
use alpheus_vocab::notify::incoming::Incoming;
use alpheus_vocab::notify::urgency::Urgency;
use std::path::PathBuf;

impl App {
    /// The picked colour's value (`[captures] pick_format`) goes to the worker, which copies it.
    pub(super) fn capture_copy_value(&mut self, colour: Rgb) {
        let value = value_text(colour, &self.bar.config.captures.pick_format);
        self.capture_deliver(Work::Text(value));
    }

    /// The frame, cut to the capture's area mapped to its pixels, goes to the worker.
    pub(super) fn capture_encode(&mut self, frame: Frame) {
        let info = self.capture.output.as_ref().and_then(|o| self.outputs.info(o));
        let area = self.capture.area.take().map(|logical| {
            let size = info.as_ref().and_then(|i| i.logical_size).map(|(w, h)| (w.max(0) as u32, h.max(0) as u32));
            let scale = info.as_ref().map_or(1, |i| i.scale_factor);
            let transform = info.as_ref().map_or(Transform::Normal, |i| transform_of(i.transform));
            buffer_area((frame.width, frame.height), logical, size, scale, transform)
        });
        self.capture_deliver(Work::Image { frame, area });
    }

    /// Hands the work to the short-lived `alpheus-capture` thread, which cuts, encodes, copies or
    /// saves a frame, or copies a value, and mails its ending back. A thread that cannot start ends
    /// the capture as failed.
    pub(super) fn capture_deliver(&mut self, work: Work) {
        let temp_dir = paths::runtime_dir().join("alpheus");
        // The annotated image is the work's to remove: a worker that never runs it must not leave
        // it in the private folder.
        let owned = work.private_file().map(str::to_owned);
        let (Some(job), Some(tx)) = (self.capture.flow.job(), self.mail.clone()) else {
            remove_unrun(&temp_dir, owned.as_deref());
            return self.capture_finish(Finish::CaptureFailed);
        };
        let generation = self.capture.flow.generation();
        // The two small files (launcher.toml, user-dirs.dirs) are read here, on the loop, as the
        // launcher reads launcher.toml at each open: read in the worker, a fault in them would come
        // before the job whose panic is caught, and the ending might never be mailed.
        let launcher = read_config(&paths::config_dir(), &self.settings.saved.launcher, &mut |_| {});
        let home = std::env::var_os("HOME").map(PathBuf::from).filter(|p| p.is_absolute());
        let dir = save_dir(&self.bar.config.captures.dir, user_folder("XDG_PICTURES_DIR").as_deref(), home.as_deref());
        let name = file_name(&LocalTime::now().0);
        // An annotation or a recognition: the name of the image its tool will open.
        let tool_input = tool_of(job.goal).map(|tool| ToolFiles::new(&temp_dir, generation, tool).input);
        let exec = self.exec.clone();
        let thread_dir = temp_dir.clone();
        let started = std::thread::Builder::new().name("alpheus-capture".into()).spawn(move || {
            let delivery = Delivery {
                job,
                copy: &launcher.copy,
                save_dir: dir.as_deref(),
                file_name: name,
                temp_dir: &thread_dir,
                tool_input: tool_input.as_deref(),
            };
            let say = |why| drop(tx.send(Mail::Capture(CaptureMail::Why(generation, why))));
            let finish = run(exec.as_ref(), work, &delivery).telling_why(say);
            // The frame and the image went with `run`: the loop frees what the thread's arena kept.
            let _ = tx.send(Mail::Capture(CaptureMail::Delivered(generation, finish)));
        });
        if started.is_err() {
            remove_unrun(&temp_dir, owned.as_deref());
            self.capture_finish(Finish::CaptureFailed);
        }
    }

    /// The capture is over: one log word, the notice, and the pages its frame held given back.
    pub(super) fn capture_finish(&mut self, finish: Finish) {
        let why = self.capture.why.take();
        self.capture_reset();
        match &finish {
            Finish::Cancelled => log("capture: cancelled"),
            Finish::Copied(_) => log("capture: copied"),
            Finish::Picked(_) => log("capture: colour copied"),
            Finish::Saved(_) => log("capture: saved"),
            Finish::CaptureFailed => log("capture: failed"),
            Finish::CopyFailed => log("capture: copy failed"),
            Finish::SaveFailed => log("capture: save failed"),
            Finish::Annotated => log("capture: annotated image copied"),
            Finish::TextCopied => log("capture: text copied"),
            Finish::ToolFailed => log("capture: tool failed"),
            // A recording's ending goes through `capture_recording_end`, a preparation through the
            // flow: neither reaches here, each still gets its word.
            Finish::Prepared => log("capture: prepared"),
            Finish::Recorded(_) => log("capture: recording saved"),
            Finish::RecordFailed => log("capture: recording failed"),
        }
        if let Some(n) = notice(&finish, self.capture.flow.last_job()) {
            self.capture_notify(n.because(&finish, why));
        }
        alpheus_paint::memory::release_memory();
    }

    /// The notice, through alpheus's own server only while it serves: app `alpheus`, critical for a
    /// failure. Under do-not-disturb it goes to the history like every notice.
    pub(super) fn capture_notify(&mut self, n: alpheus_captures::steps::notice::Notice) {
        if !self.notifications().is_some_and(|n| n.held()) {
            log("capture: no notification (not serving)");
            return;
        }
        let incoming = Incoming {
            app_name: "alpheus".into(),
            replaces_id: 0,
            summary: n.summary.into(),
            body: n.body,
            actions: Vec::new(),
            urgency: if n.critical { Urgency::Critical } else { Urgency::Normal },
            expire_ms: -1,
            desktop_entry: None,
            category: None,
            transient: false,
            resident: false,
            tag: None,
        };
        self.bus.post(incoming, Posting::PLAIN);
    }
}
