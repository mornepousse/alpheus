//! Dictation, wired: carries out the model's `DAct`s with watched children. One child at a time
//! (recorder, recogniser, then the typer or the copy), each on its own pidfd (`app.rs`), and the
//! one deadline of the cap. The text goes by standard input only; the private files are 0600 in
//! `$XDG_RUNTIME_DIR/alpheus` and removed whatever the end.
//!
//! Never:
//! - put the text in an argv, a log or a note: `fill` takes none;
//! - signal anything but the recorder this started (`interrupt`);
//! - keep a text once it was handed over: it is wiped.

use super::super::argv::fill;
use super::super::dictation::{Copy, DAct, Dictation, Ends, Phase};
use super::super::files::{DICTATION_TXT, DICTATION_WAV};
use super::super::{Note, VoiceConfig};
use super::{Running, Who};
use crate::features::notify::{Incoming, Urgency};
use crate::log::write as log;
use crate::session_bus::notifications::minute_now;
use crate::state_file::{PrivateRead, read_private, remove_private, write_private};
use crate::wayland::App;
use alpheus_common::exec::{Executor, Watched, WatchedInput};
use alpheus_common::launcher_ipc::{DictateVerb, wipe};
use std::cell::OnceCell;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// The most a transcript may print: past it the run is a failure.
const MAX_TEXT: u64 = 256 * 1024;

/// What a step needs from outside: the executor, the private folder, the configuration and the
/// copy command (read from `launcher.toml` only when a text needs it).
pub(in crate::features::voice) struct Cx<'a> {
    pub exec: &'a dyn Executor,
    pub dir: &'a Path,
    pub config: &'a VoiceConfig,
    pub copy_source: &'a dyn Fn() -> Vec<String>,
    pub copy: OnceCell<Vec<String>>,
}

impl Cx<'_> {
    fn copy(&self) -> &[String] {
        self.copy.get_or_init(|| (self.copy_source)())
    }

    fn ends(&self) -> Ends {
        Ends { can_type: !self.config.typer.is_empty(), can_copy: !self.copy().is_empty() }
    }
}

/// What a step asks of the glue.
#[derive(Default)]
pub(in crate::features::voice) struct Out {
    /// A child was started: its pidfd goes on the loop.
    pub started: bool,
    /// A watch to take off the loop (its child was replaced or ended).
    pub unwatch: Option<smithay_client_toolkit::reexports::calloop::RegistrationToken>,
    pub note: Option<Note>,
    pub failed: bool,
    /// A reading the key stopped first: its glue (watches, files) is the reading's.
    pub read: super::read::ReadOut,
}

/// What a pidfd turning readable meant.
pub(in crate::features::voice) enum Ready {
    /// A child that is not ours any more: its watch goes.
    Stale,
    /// Not ended yet.
    Pending,
    Ended(Out),
}

pub(in crate::features::voice) struct Dictator {
    model: Dictation,
    running: Option<Running>,
    generation: u64,
    /// The transcript while it is typed or copied.
    text: Option<String>,
    cap: Option<Instant>,
    /// When a recorder that was told to stop is ended: set with the stop, cleared once it is not
    /// stopping.
    stop_by: Option<Instant>,
    /// Files may exist (a dictation was started): the drop removes them.
    touched: bool,
}

impl Dictator {
    pub fn new(config: &VoiceConfig) -> Dictator {
        let max = std::time::Duration::from_secs(u64::from(config.max_seconds));
        Dictator { model: Dictation::new(max), running: None, generation: 0, text: None, cap: None, stop_by: None, touched: false }
    }

    /// The limit of the next recording (`[voice] max_seconds` from the control center).
    pub fn set_max(&mut self, seconds: u32) {
        self.model.set_max(std::time::Duration::from_secs(u64::from(seconds)));
    }

    /// What the pill says of it, if anything.
    pub fn view(&self) -> Option<super::super::dictation::DictView> {
        self.model.view()
    }

    pub fn running(&self) -> bool {
        self.model.running()
    }

    /// The cap's deadline: set at the start of a recording, cleared with it.
    pub fn cap(&self) -> Option<Instant> {
        self.cap
    }

    /// The stop limit's deadline: set with the stop key, cleared once the recorder is not stopping.
    pub fn stop_by(&self) -> Option<Instant> {
        self.stop_by
    }

    pub fn running_child(&mut self) -> Option<&mut Running> {
        self.running.as_mut()
    }

    /// A verb. The key while idle stops a reading first (`stop_reading`: the microphone would
    /// record the voice).
    pub fn verb(&mut self, cx: &Cx, verb: DictateVerb, stop_reading: &mut dyn FnMut()) -> Out {
        let acts = match verb {
            DictateVerb::Toggle => {
                if self.model.phase() == Phase::Idle {
                    stop_reading();
                }
                self.model.key()
            }
            DictateVerb::Cancel => self.model.cancel(),
        };
        self.carry(cx, acts)
    }

    /// The cap's deadline came.
    pub fn cap_reached(&mut self, cx: &Cx) -> Out {
        let acts = self.model.cap_reached();
        self.carry(cx, acts)
    }

    /// The stop limit passed: a recorder still running is ended and its file read.
    pub fn stop_limit_reached(&mut self, cx: &Cx) -> Out {
        let acts = self.model.stop_limit_reached(recorded(cx.dir));
        self.carry(cx, acts)
    }

    /// A child's pidfd turned readable.
    pub fn child_ready(&mut self, cx: &Cx, who: Who, generation: u64) -> Ready {
        // The reading's children (engine, player) are the reading's, never a dictation's.
        if matches!(who, Who::Engine | Who::Player) {
            return Ready::Stale;
        }
        let Some(run) = self.running.as_mut().filter(|r| r.who == who && r.generation == generation) else { return Ready::Stale };
        let Some(code) = run.child.try_exit() else { return Ready::Pending };
        // The loop removes this watch on our answer: it must not be removed again.
        self.running = None;
        let acts = match who {
            Who::Recorder => self.model.recorder_ended(recorded(cx.dir)),
            Who::Recogniser => {
                let text = match read_private(cx.dir, DICTATION_TXT, MAX_TEXT) {
                    PrivateRead::Bytes(mut b) => {
                        let text = String::from_utf8_lossy(&b).into_owned();
                        b.fill(0);
                        Some(text)
                    }
                    PrivateRead::TooLarge(mut b) => {
                        b.fill(0);
                        None
                    }
                    _ => None,
                };
                let ends = cx.ends();
                self.model.recogniser_ended(code, text, &ends)
            }
            Who::Typer => {
                let text = self.text.take().unwrap_or_default();
                let ends = cx.ends();
                self.model.typer_ended(code == Some(0), text, &ends)
            }
            Who::Copier | Who::Engine | Who::Player => {
                wipe_opt(&mut self.text);
                self.model.copy_ended(code == Some(0))
            }
        };
        Ready::Ended(self.carry(cx, acts))
    }

    /// A child that cannot be watched, so nobody would hear its end: given up.
    pub fn give_up(&mut self, cx: &Cx) -> Out {
        let acts = self.model.fail();
        self.running = None;
        wipe_opt(&mut self.text);
        self.carry(cx, acts)
    }

    /// The daemon stops: the child killed and reaped (its drop), the files removed, the text wiped.
    pub fn shutdown(&mut self, dir: &Path) {
        self.running = None;
        wipe_opt(&mut self.text);
        if self.touched {
            remove_files(dir);
        }
    }

    /// Carries out `acts`; a start that fails feeds the model its failure, whose acts follow.
    fn carry(&mut self, cx: &Cx, acts: Vec<DAct>) -> Out {
        let mut out = Out::default();
        let mut queue: VecDeque<DAct> = acts.into();
        while let Some(act) = queue.pop_front() {
            let more = self.act(cx, act, &mut out);
            queue.extend(more);
        }
        if !self.model.recording() {
            self.cap = None;
        }
        if self.model.phase() != Phase::Stopping {
            self.stop_by = None;
        }
        out
    }

    fn act(&mut self, cx: &Cx, act: DAct, out: &mut Out) -> Vec<DAct> {
        match act {
            DAct::Record => self.record(cx, out),
            DAct::ArmCap(d) => {
                self.cap = Some(Instant::now() + d);
                Vec::new()
            }
            DAct::ArmStop(d) => {
                self.stop_by = Some(Instant::now() + d);
                Vec::new()
            }
            DAct::Interrupt => {
                if let Some(run) = self.running.as_mut().filter(|r| r.who == Who::Recorder) {
                    run.child.interrupt();
                }
                Vec::new()
            }
            DAct::EndRecorder | DAct::EndRecogniser => {
                self.end_child(out);
                Vec::new()
            }
            DAct::Transcribe => self.transcribe(cx, out),
            DAct::Type(text) => self.type_text(cx, text, out),
            DAct::Copy(copy) => self.copy(cx, copy, out),
            DAct::RemoveFiles => {
                remove_files(cx.dir);
                Vec::new()
            }
            DAct::Note(note) => {
                out.note = Some(note);
                Vec::new()
            }
            DAct::Failed => {
                out.failed = true;
                Vec::new()
            }
            DAct::Clear => {
                self.end_child(out);
                wipe_opt(&mut self.text);
                Vec::new()
            }
        }
    }

    fn record(&mut self, cx: &Cx, out: &mut Out) -> Vec<DAct> {
        self.touched = true;
        let wav = cx.dir.join(DICTATION_WAV);
        let started = write_private(cx.dir, DICTATION_WAV, b"").is_ok()
            && self.start(&cx.config.record, Who::Recorder, out, |argv| {
                start(cx.exec, &fill(argv, Some(&wav), None, None, None, None), None, None)
            });
        if started { Vec::new() } else { self.model.recorder_ended(false) }
    }

    fn transcribe(&mut self, cx: &Cx, out: &mut Out) -> Vec<DAct> {
        let (wav, txt) = (cx.dir.join(DICTATION_WAV), cx.dir.join(DICTATION_TXT));
        let started = write_private(cx.dir, DICTATION_TXT, b"").is_ok()
            && self.start(&cx.config.stt, Who::Recogniser, out, |argv| {
                start(cx.exec, &fill(argv, None, Some(&wav), None, None, None), None, Some(&txt))
            });
        if started { Vec::new() } else { self.model.recogniser_ended(None, None, &cx.ends()) }
    }

    fn type_text(&mut self, cx: &Cx, mut text: String, out: &mut Out) -> Vec<DAct> {
        let started =
            self.start(&cx.config.typer, Who::Typer, out, |argv| start(cx.exec, argv, Some(WatchedInput::Bytes(text.as_bytes())), None));
        if started {
            self.text = Some(text);
            return Vec::new();
        }
        let acts = self.model.typer_ended(false, std::mem::take(&mut text), &cx.ends());
        wipe(&mut text);
        acts
    }

    fn copy(&mut self, cx: &Cx, copy: Copy, out: &mut Out) -> Vec<DAct> {
        let (mut text, over) = match copy {
            Copy::Bytes(t) => (t, false),
            Copy::File(t) => (t, true),
        };
        let path = cx.dir.join(DICTATION_TXT);
        let started = (!over || write_private(cx.dir, DICTATION_TXT, text.as_bytes()).is_ok())
            && self.start(cx.copy(), Who::Copier, out, |argv| {
                let input = if over { WatchedInput::File(&path) } else { WatchedInput::Bytes(text.as_bytes()) };
                start(cx.exec, argv, Some(input), None)
            });
        wipe(&mut text);
        if started { Vec::new() } else { self.model.copy_ended(false) }
    }

    /// Starts `argv` as `who`, replacing the running child (whose watch goes). False: nothing started.
    fn start(&mut self, template: &[String], who: Who, out: &mut Out, spawn: impl FnOnce(&[String]) -> Option<Box<dyn Watched>>) -> bool {
        let Some(child) = spawn(template) else { return false };
        self.end_child(out);
        self.generation += 1;
        self.running = Some(Running { child, who, generation: self.generation, token: None });
        out.started = true;
        true
    }

    /// The running child dropped (killed and reaped when it still runs); its watch to be removed.
    fn end_child(&mut self, out: &mut Out) {
        if let Some(run) = self.running.take() {
            debug_assert!(out.unwatch.is_none(), "one watch is removed per answer");
            out.unwatch = run.token;
            out.started = false;
        }
    }
}

/// The recording's file holds something.
fn recorded(dir: &Path) -> bool {
    std::fs::symlink_metadata(dir.join(DICTATION_WAV)).is_ok_and(|m| m.is_file() && m.len() > 0)
}

/// `argv` started: the program and its arguments, with an input and a file for its output.
pub(super) fn start(
    exec: &dyn Executor,
    argv: &[String],
    input: Option<WatchedInput<'_>>,
    stdout: Option<&PathBuf>,
) -> Option<Box<dyn Watched>> {
    let (program, args) = argv.split_first()?;
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let stdout = stdout.map(PathBuf::as_path);
    match input {
        Some(input) => exec.spawn_watched_with_input(program, &args, input, stdout),
        None => exec.spawn_watched(program, &args, stdout),
    }
    .ok()
}

/// The notice, through alpheus's own server only while it serves: critical, in fixed words.
pub(super) fn failed(app: &mut App) {
    log("voice: dictation failed");
    notify_critical(app, "Dictation", "Dictation failed");
}

/// A critical notice in fixed words, through alpheus's own server only while it serves.
pub(super) fn notify_critical(app: &mut App, summary: &'static str, body: &'static str) {
    if !app.notifications().is_some_and(|s| s.held()) {
        return;
    }
    let incoming = Incoming {
        app_name: "alpheus".into(),
        replaces_id: 0,
        summary: summary.into(),
        body: body.into(),
        actions: Vec::new(),
        urgency: Urgency::Critical,
        expire_ms: -1,
        desktop_entry: None,
        category: None,
        transient: false,
        resident: false,
        tag: None,
    };
    app.notify_act(move |s| {
        s.act(|c| {
            c.notify(incoming, Instant::now(), minute_now());
            c.take_effects()
        });
    });
}

fn remove_files(dir: &Path) {
    let _ = remove_private(dir, DICTATION_WAV);
    let _ = remove_private(dir, DICTATION_TXT);
}

fn wipe_opt(text: &mut Option<String>) {
    if let Some(mut t) = text.take() {
        wipe(&mut t);
    }
}

#[cfg(test)]
mod tests;
