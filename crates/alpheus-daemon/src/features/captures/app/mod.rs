//! The captures on the daemon's state: the verbs, the flow's steps and the frame.
//!
//! The worker thread that encodes and delivers the frame, and the notice, are here too.
//!
//! Never: ask for a frame in the turn the selector was destroyed; keep a frame, a thread or a file
//! once the capture has ended; write a path, a geometry, an output name or a file name into a log
//! line; poll or keep a timer armed when no frame is awaited; signal anything but the recorder it
//! started.
//! See: docs/features/captures.md, docs/decisions.md ("A capture waits for the selector's removal",
//! "A capture never touches the clipboard unless it succeeded")

mod children;
mod deliver;
mod flow;
mod record;

use super::screencopy::pending_frame::PendingFrame;
// The folder's children reach `Mail` through this import (`super::Mail`): the feature's one dependence on the root, counted once.
use crate::startup::mail::Mail;
use crate::wayland::App;
use alpheus_base::log::write as log;
use alpheus_captures::output::paths::user_dir;
use alpheus_captures::output::record::Recording;
use alpheus_captures::output::tool_files::ToolFiles;
use alpheus_captures::output::tools::Tool;
use alpheus_captures::pixels::rect::Rect;
use alpheus_captures::request::goal::Goal;
use alpheus_captures::request::job::Job;
use alpheus_captures::request::scope::Scope;
use alpheus_captures::steps::cause::Cause;
use alpheus_captures::steps::flow::Flow;
use alpheus_common::exec::watched::Watched;
use alpheus_common::theme::settings::read_capped;
use alpheus_surface::deadline::DeadlineTimer;
use smithay_client_toolkit::dispatch2::Dispatch2;
use smithay_client_toolkit::reexports::calloop::RegistrationToken;
use smithay_client_toolkit::reexports::client::protocol::wl_callback::{self, WlCallback};
use smithay_client_toolkit::reexports::client::protocol::wl_output::WlOutput;
use smithay_client_toolkit::reexports::client::{Connection, QueueHandle};
use std::path::PathBuf;
use std::time::Instant;

/// Everything the captures keep on the `App`: the flow, and while one runs, its output and area.
pub(crate) struct CaptureApp {
    flow: Flow,
    /// The output being captured: the focused one at the verb (the selector's own for an area).
    output: Option<WlOutput>,
    /// The area, in the output's logical pixels; none for the whole screen.
    area: Option<Rect>,
    /// The frame asked and not yet answered, so a capture that gives up can destroy it.
    pending: Option<PendingFrame>,
    /// When the frame is due, while one is awaited; the timer is armed for it and nothing else.
    due: Option<Instant>,
    timer: DeadlineTimer,
    /// Why the worker's copy or save failed, until its ending is told.
    why: Option<Cause>,
    /// The external tool of the capture in progress, while it runs.
    tool: Option<ToolRun>,
    /// The recording, while it runs: beside the captures, never in their slot.
    recording: Option<RecordRun>,
}

/// An external tool running for capture `generation`: the child, its files, and the loop's watch on
/// its pidfd.
struct ToolRun {
    child: Box<dyn Watched>,
    files: ToolFiles,
    tool: Tool,
    generation: u64,
    watch: Option<RegistrationToken>,
}

/// The recorder running, and the loop's watch on its pidfd.
struct RecordRun {
    recording: Recording,
    watch: Option<RegistrationToken>,
}

/// Which watched child a pidfd's readiness is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Child {
    /// The external tool of capture number `.0`.
    Tool(u64),
    Recorder,
}

/// What a recording's notice is about, whatever capture ran since it started.
const RECORD_JOB: Job = Job { scope: Scope::Screen, goal: Goal::Record };

/// The user data of the round trip that waits for what just closed, with the capture it is for.
pub struct Settled(pub u64);

/// The external tool a goal hands its image to, if any.
fn tool_of(goal: Goal) -> Option<Tool> {
    match goal {
        Goal::Annotate => Some(Tool::Annotate),
        Goal::Ocr => Some(Tool::Ocr),
        Goal::Copy | Goal::Save | Goal::Record => None,
    }
}

impl CaptureApp {
    pub(crate) fn new() -> CaptureApp {
        CaptureApp {
            flow: Flow::default(),
            output: None,
            area: None,
            pending: None,
            due: None,
            timer: DeadlineTimer::new(),
            why: None,
            tool: None,
            recording: None,
        }
    }

    /// Whether alpheus records the screen: the Tools menu then shows "Stop recording".
    pub(crate) fn is_recording(&self) -> bool {
        self.recording.is_some()
    }

    /// `--capture stop` or the Stop row: SIGINT to the recorder alone; its end comes back through its
    /// pidfd. False when nothing records.
    fn stop(&mut self) -> bool {
        let Some(run) = self.recording.as_mut() else { return false };
        run.recording.stop();
        log("capture: stopping the recording");
        true
    }

    /// The number of the capture in progress (or the last one), for an answer of the picker.
    pub(super) fn generation(&self) -> u64 {
        self.flow.generation()
    }

    /// The output being captured, for the picker that opens over it.
    pub(super) fn output(&self) -> Option<WlOutput> {
        self.output.clone()
    }
}

impl Dispatch2<WlCallback, App> for Settled {
    fn event(&self, app: &mut App, _: &WlCallback, event: wl_callback::Event, _: &Connection, _: &QueueHandle<App>) {
        if matches!(event, wl_callback::Event::Done { .. }) {
            let generation = self.0;
            app.capture_guarded("settled", |app| {
                let step = app.capture.flow.settled(generation);
                app.capture_step(step);
            });
        }
    }
}

/// One of the user's folders, `key` (`XDG_PICTURES_DIR`, `XDG_VIDEOS_DIR`): the variable when
/// absolute, else its entry of `user-dirs.dirs` (read, at most 64 KiB, at each use: nothing is kept).
fn user_folder(key: &str) -> Option<PathBuf> {
    let absolute = |k: &str| std::env::var_os(k).map(PathBuf::from).filter(|p| p.is_absolute());
    if let Some(p) = absolute(key) {
        return Some(p);
    }
    let home = absolute("HOME")?;
    let config = absolute("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"));
    user_dir(&read_capped(&config.join("user-dirs.dirs")).ok()?, key, &home)
}
