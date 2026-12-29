//! The capture's watched children: the external tool started and judged.
//!
//! The pidfd watches tell when the tool or the recorder ended.

use super::{Child, ToolRun, tool_of};
use crate::wayland::App;
use alpheus_base::log::write as log;
use alpheus_captures::output::deliver::Work;
use alpheus_captures::output::tool_files::ToolFiles;
use alpheus_captures::output::tools::{Tool, judge, start as start_tool};
use alpheus_captures::steps::finish::Finish;
use alpheus_captures::steps::step::Step;
use alpheus_captures::steps::tool_end::ToolEnd;
use alpheus_common::paths;
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::{Interest, Mode, PostAction, RegistrationToken};
use std::os::fd::OwnedFd;

impl App {
    /// Starts the external tool of the capture in progress on the image the worker wrote, and
    /// watches its pidfd: its end comes back through `capture_child_ready`, however long the user
    /// keeps it open, with no thread and no timer. A tool that cannot start, or cannot be watched,
    /// fails the capture.
    pub(super) fn capture_run_tool(&mut self) {
        let generation = self.capture.flow.generation();
        let Some(tool) = self.capture.flow.job().and_then(|job| tool_of(job.goal)) else {
            let step = self.capture.flow.tool_ended(generation, ToolEnd::Failed);
            return self.capture_step(step);
        };
        let files = ToolFiles::new(&paths::runtime_dir().join("alpheus"), generation, tool);
        let template = match tool {
            Tool::Annotate => self.bar.config.captures.annotate.clone(),
            Tool::Ocr => self.bar.config.captures.ocr.clone(),
        };
        let Some(child) = start_tool(self.exec.as_ref(), tool, template.as_ref(), &files) else {
            log("capture: tool could not start");
            let step = self.capture.flow.tool_ended(generation, ToolEnd::Failed);
            return self.capture_step(step);
        };
        let Some(watch) = self.capture_watch(child.exit_fd(), Child::Tool(generation)) else {
            log("capture: tool could not be watched");
            drop(child);
            files.remove();
            let step = self.capture.flow.tool_ended(generation, ToolEnd::Failed);
            return self.capture_step(step);
        };
        self.capture.tool = Some(ToolRun { child, files, tool, generation, watch: Some(watch) });
        log("capture: tool started");
    }

    /// Puts a watched child's pidfd on the event loop: readable once the child has ended, and quiet
    /// until then (it never wakes the loop while the tool or the recorder runs). None without a loop
    /// or a descriptor.
    pub(super) fn capture_watch(&self, fd: Option<OwnedFd>, child: Child) -> Option<RegistrationToken> {
        let (Some(handle), Some(fd)) = (self.loop_handle.clone(), fd) else { return None };
        let source = Generic::new(fd, Interest::READ, Mode::Level);
        handle.insert_source(source, move |_, _, app: &mut App| Ok(app.capture_child_ready(child))).ok()
    }

    /// Takes a child's watch off the loop (a run given up from outside its own callback).
    pub(super) fn capture_unwatch(&self, watch: Option<RegistrationToken>) {
        if let (Some(handle), Some(token)) = (self.loop_handle.as_ref(), watch) {
            handle.remove(token);
        }
    }

    /// A watched pidfd turned readable: the child it is for has ended (its end is read, which reaps
    /// it), and its watch goes with this answer. A pidfd of a child no longer kept is dropped too.
    fn capture_child_ready(&mut self, child: Child) -> PostAction {
        let ended = self.capture_guarded("child", |app| match child {
            Child::Tool(generation) => {
                let Some(run) = app.capture.tool.as_mut().filter(|run| run.generation == generation) else { return true };
                let Some(exit) = run.child.try_exit() else { return false };
                // The loop removes this watch on our answer: it must not be removed again.
                run.watch = None;
                app.capture_tool_ended(exit);
                true
            }
            Child::Recorder => {
                let Some(run) = app.capture.recording.as_mut() else { return true };
                let Some(exit) = run.recording.try_exit() else { return false };
                run.watch = None;
                app.capture_recording_end(exit);
                true
            }
        });
        // A panic was caught and the capture reset: the watch goes, whatever it was for. The reset
        // leaves a recording alone, but without its watch nobody would hear it end: it goes too.
        if ended.is_none() && child == Child::Recorder {
            self.capture_recording_lost();
        }
        if ended.unwrap_or(true) { PostAction::Remove } else { PostAction::Continue }
    }

    /// A panic while the recorder's end was read: the recording is dropped and judged failed, so it
    /// is not live any more and the glyph goes off, rather than stay lit with a Stop that reaches
    /// nobody. Its pidfd turned readable, so the recorder has ended and the drop only reaps it. The
    /// notice is guarded as well: a second panic must not turn a lost recording into a crash.
    fn capture_recording_lost(&mut self) {
        let lost = self.capture.recording.take();
        drop(lost);
        self.capture_guarded("recording lost", |app| app.capture_recording_notify(Finish::RecordFailed));
    }

    /// The external tool ended with `exit`: what it left decides (`tools::judge`), and the flow says
    /// what follows; the annotated image goes to the worker, which copies it and removes the file.
    fn capture_tool_ended(&mut self, exit: Option<i32>) {
        let Some(run) = self.capture.tool.take() else { return };
        let end = judge(run.tool, exit, &run.files);
        match &end {
            ToolEnd::Annotated => log("capture: tool wrote an image"),
            ToolEnd::Text(_) => log("capture: tool printed text"),
            ToolEnd::Cancelled => log("capture: tool closed with nothing"),
            ToolEnd::Failed => log("capture: tool failed"),
        }
        match self.capture.flow.tool_ended(run.generation, end) {
            Step::CopyAnnotated => self.capture_deliver(Work::Annotated(run.files.output)),
            step => {
                // Whatever is left of the run (an image nobody will copy) goes.
                run.files.remove();
                self.capture_step(step);
            }
        }
    }
}
