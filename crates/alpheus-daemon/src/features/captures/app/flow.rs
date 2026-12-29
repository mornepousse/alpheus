//! The capture's flow carried out on the daemon, from the verb to the frame answered.
//!
//! Its steps: the verb, the guard, the reset, the frame's deadline, the selector's and the
//! picker's answers, and the frame asked and answered.

use super::{Mail, Settled};
use crate::features::captures::capture_mail::CaptureMail;
use crate::features::captures::screencopy::capture_done::CaptureDone;
use crate::features::captures::screencopy::capture_error::CaptureError;
use crate::features::captures::select_app::{focused_output, guarded};
use crate::wayland::App;
use alpheus_base::log::write as log;
use alpheus_captures::output::deliver::Work;
use alpheus_captures::pixels::frame::Frame;
use alpheus_captures::pixels::rect::Rect;
use alpheus_captures::request::goal::Goal;
use alpheus_captures::request::job::Job;
use alpheus_captures::request::plan::{Plan, plan};
use alpheus_captures::request::refusal::Refusal;
use alpheus_captures::steps::flow::GRAB_LIMIT;
use alpheus_captures::steps::pick_answer::PickAnswer;
use alpheus_captures::steps::selector_answer::SelectorAnswer;
use alpheus_captures::steps::step::Step;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use smithay_client_toolkit::reexports::client::protocol::wl_output::WlOutput;
use smithay_client_toolkit::reexports::client::{Connection, Proxy};
use std::time::Instant;

impl App {
    /// `alpheus-launch --capture <word>` (`shell/socket/glue/mod.rs`). A capture that cannot run says
    /// why (the reply is an error, exit 2); one asked while another runs is ignored, with a log word.
    pub(crate) fn capture_verb(&mut self, request: &Request) -> Reply {
        let Request::Capture(verb) = request else { return Reply::Done };
        match plan(*verb, self.screencopy.is_some(), alpheus_captures::request::tools::tools_named(&self.bar.config.captures)) {
            Plan::Refuse(why) => {
                log("capture: refused");
                Reply::Error(why.text().into())
            }
            Plan::Stop => {
                if self.capture.stop() {
                    Reply::Done
                } else {
                    log("capture: not recording");
                    Reply::Error(Refusal::NotRecording.text().into())
                }
            }
            // One recording at a time: a second one is ignored, as a second capture is.
            Plan::Capture(job) if job.goal == Goal::Record && self.capture.recording.is_some() => {
                log("capture: already recording");
                Reply::Done
            }
            Plan::Select => {
                // The debug selector is not a capture's: while one runs, its selector is not ours to toggle.
                if self.capture.flow.is_busy() {
                    log("capture: busy");
                } else {
                    self.select_toggle();
                }
                Reply::Done
            }
            Plan::Capture(job) => {
                self.capture_guarded("verb", |app| app.capture_begin(job));
                Reply::Done
            }
        }
    }

    /// Runs a capture entry point; a panic ends the capture, the bar goes on.
    pub(crate) fn capture_guarded<R>(&mut self, what: &str, f: impl FnOnce(&mut App) -> R) -> Option<R> {
        let r = guarded(what, || f(self));
        if r.is_none() {
            self.capture_reset();
        }
        r
    }

    /// Back to rest: nothing of the capture is kept, the frame asked is given up, the timer disarmed,
    /// an open picker goes with its frame (without an answer: the flow is the one resetting), and a
    /// tool still running is stopped with its files. A recording is not the capture's: it goes on.
    pub(super) fn capture_reset(&mut self) {
        self.capture.flow.finished();
        if let Some(run) = self.capture.tool.take() {
            self.capture_unwatch(run.watch);
            // Dropping the child kills it with its group, then the files go.
            drop(run.child);
            run.files.remove();
        }
        let out = self.pick.discard();
        self.map_pick(out);
        self.capture.output = None;
        self.capture.area = None;
        if let Some(pending) = self.capture.pending.take() {
            pending.cancel();
        }
        self.capture.due = None;
        self.capture_timer_sync();
    }

    /// The timer follows the awaited frame's due time: armed only while one is awaited.
    fn capture_timer_sync(&mut self) {
        let at = self.capture.due;
        self.capture.timer.sync_opt(self.loop_handle.as_ref(), at, App::capture_tick);
    }

    /// The frame did not come in time (the timer's callback: its source is dropped, `fired` says so):
    /// the capture fails, the frame object is destroyed, and the slot is free.
    pub(crate) fn capture_tick(app: &mut App, _now: Instant) {
        app.capture.timer.fired();
        app.capture.due = None;
        app.capture_guarded("timeout", |app| {
            let generation = app.capture.flow.generation();
            let step = app.capture.flow.grab_expired(generation);
            if matches!(step, Step::Finish(_)) {
                log("capture: frame timed out");
            }
            if let Some(pending) = app.capture.pending.take() {
                pending.cancel();
            }
            app.capture_step(step);
        });
        app.capture_timer_sync();
    }

    pub(crate) fn capture_begin(&mut self, job: Job) {
        let Some(step) = self.capture.flow.begin(job) else {
            log("capture: busy");
            // The editor stays open as long as the user likes: say why the verb did nothing.
            if let Some(n) = self.capture.flow.ignored_notice() {
                self.capture_notify(n);
            }
            return;
        };
        // A capture of the whole screen has no selector, but a menu may be closing: it waits too.
        self.capture.output = focused_output(&self.bar.compositor, &self.outputs);
        self.capture_step(step);
    }

    /// Carries out what the flow says next.
    pub(super) fn capture_step(&mut self, step: Step) {
        match step {
            Step::Select => {
                let qh = self.qh.clone();
                self.select_open(&qh, Some(self.capture.flow.generation()));
            }
            Step::Settle => self.capture_settle(),
            Step::Grab(area) => self.capture_grab(area),
            Step::Copy(colour) => self.capture_copy_value(colour),
            Step::RunTool => self.capture_run_tool(),
            Step::CopyText(text) => self.capture_deliver(Work::Recognised(text)),
            Step::Record(area) => self.capture_record(area),
            // The frame is in hand where the first two come (`capture_frame`), the tool's file where
            // the third does (`capture_tool_ended`): handled there.
            Step::Encode | Step::Pick | Step::CopyAnnotated | Step::Nothing => {}
            Step::Finish(finish) => self.capture_finish(finish),
        }
        self.capture_timer_sync();
    }

    /// The selector answered (`select_app/mod.rs`, once its surface is destroyed): the flow decides what
    /// that means for capture `generation`, the one that opened the selector: an earlier capture's
    /// selector (left open by a reset) sets nothing here, and the flow ignores it.
    pub(crate) fn capture_selected(&mut self, output: Option<WlOutput>, generation: u64, answer: SelectorAnswer) {
        if self.capture.flow.is_busy() && generation == self.capture.flow.generation() {
            self.capture.output = output;
            self.capture.area = match answer {
                SelectorAnswer::Area(area) => Some(area),
                SelectorAnswer::Cancelled | SelectorAnswer::Failed => None,
            };
        }
        self.capture_guarded("selected", |app| {
            let step = app.capture.flow.selected(generation, answer);
            app.capture_step(step);
        });
    }

    /// Waits for the compositor: a `wl_display.sync` sent after the selector's destruction comes back
    /// once the compositor has handled it, so a frame asked then is drawn without the dim. With no
    /// way to ask (no output, no connection) the frame is asked at once.
    fn capture_settle(&mut self) {
        let connection = self.capture.output.as_ref().and_then(|o| o.backend().upgrade()).map(Connection::from_backend);
        if let Some(connection) = connection {
            connection.display().sync(&self.qh, Settled(self.capture.flow.generation()));
            log("capture: waiting for the compositor");
        } else {
            let step = self.capture.flow.settled(self.capture.flow.generation());
            self.capture_step(step);
        }
    }

    /// Asks for the frame of the output; its answer comes back as `Mail::Capture`, numbered by the
    /// capture it is for, and a deadline (`GRAB_LIMIT`) fails the capture if it never does.
    fn capture_grab(&mut self, area: Option<Rect>) {
        self.capture.area = area;
        let generation = self.capture.flow.generation();
        let (Some(output), Some(tx)) = (self.capture.output.clone(), self.mail.clone()) else {
            let step = self.capture.flow.grabbed(generation, false);
            return self.capture_step(step);
        };
        let done: CaptureDone = Box::new(move |result| {
            // A closed channel means the loop has gone: nobody is left to hear the frame.
            let _ = tx.send(Mail::Capture(CaptureMail::Frame(generation, result)));
        });
        let qh = self.qh.clone();
        if let Some(pending) = self.capture_output(&output, &qh, done) {
            self.capture.pending = Some(pending);
            self.capture.due = Some(Instant::now() + GRAB_LIMIT);
            log("capture: frame asked");
        } else {
            let step = self.capture.flow.grabbed(generation, false);
            self.capture_step(step);
        }
    }

    /// A capture mail, on the loop's thread.
    pub(crate) fn capture_mail(&mut self, mail: CaptureMail) {
        self.capture_guarded("mail", |app| match mail {
            CaptureMail::Frame(generation, result) => app.capture_frame(generation, result),
            CaptureMail::Why(generation, why) => {
                app.capture.why = (generation == app.capture.flow.generation()).then_some(why);
            }
            CaptureMail::Delivered(generation, finish) => {
                let step = app.capture.flow.delivered(generation, finish);
                app.capture_step(step);
            }
        });
    }

    /// The compositor's answer for capture `generation`: a frame goes to the worker, an error ends
    /// the capture. An answer of another capture (one that timed out) is dropped unread.
    fn capture_frame(&mut self, generation: u64, result: Result<Frame, CaptureError>) {
        if generation != self.capture.flow.generation() || !self.capture.flow.waits_for_frame() {
            log("capture: late frame ignored");
            drop(result);
            alpheus_paint::memory::release_memory();
            return;
        }
        // It answered: nothing is pending, nothing is due.
        self.capture.pending = None;
        self.capture.due = None;
        match result {
            Ok(frame) => match self.capture.flow.grabbed(generation, true) {
                Step::Encode => self.capture_encode(frame),
                Step::Pick => self.pick_open(frame, generation),
                step => {
                    drop(frame);
                    alpheus_paint::memory::release_memory();
                    self.capture_step(step);
                }
            },
            Err(error) => {
                match error {
                    CaptureError::Failed => log("capture: frame failed"),
                    CaptureError::Unsupported => log("capture: frame unsupported"),
                    CaptureError::Buffer => log("capture: frame buffer failed"),
                }
                let step = self.capture.flow.grabbed(generation, false);
                self.capture_step(step);
            }
        }
        self.capture_timer_sync();
    }

    /// The picker answered (`pick_app/mod.rs`, once its surface and its frame are gone): the flow decides
    /// what that means for capture `generation`, the one that opened it.
    pub(crate) fn capture_picked(&mut self, generation: u64, answer: PickAnswer) {
        self.capture_guarded("picked", |app| {
            let step = app.capture.flow.picked(generation, answer);
            app.capture_step(step);
        });
    }
}
