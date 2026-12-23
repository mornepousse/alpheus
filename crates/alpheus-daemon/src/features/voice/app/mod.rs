//! The voice feature's object on `App`: its configuration and, for now, what it answers to the
//! verbs (each later task fills one in).

mod dictate;
mod read;
mod state;

use super::dictation::DictView;
use super::pill::PillView;
use super::settings::{self, Held};
use super::surface;
use super::{KeyAct, Lexicon, Note, State, Verb, VoiceConfig, load_lexicon, prepare, verdict};
use crate::deadline::DeadlineTimer;
use crate::features::captures::{Plan, plan_read};
use crate::wayland::App;
use alpheus_base::log::write as log;
use alpheus_common::exec::Watched;
use alpheus_common::launcher_ipc::{DictateVerb, ReadVerb, Reply, Request, wipe};
use dictate::{Cx, Dictator, Out, Ready};
use read::Reading;
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::{Interest, Mode, PostAction, RegistrationToken};
use std::path::PathBuf;
use std::time::Instant;

/// Where a text to read came from, stamped with the key press that asked for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Selection(Instant),
    Area(Instant),
    /// The configured sample sentence (the control center's Voice tab).
    Sample(Instant),
}

/// What `[voice]` switched on, and the state of what runs. Nothing is bound or armed while both
/// halves are off.
pub(crate) struct VoiceApp {
    config: VoiceConfig,
    /// What the pill says for a moment (the pill reads it).
    note: Option<Note>,
    /// When the note goes (the one timer below).
    note_until: Option<Instant>,
    no_protocol_logged: bool,
    lexicon_skip_logged: bool,
    /// When `--read area` was pressed: the stamp of the text its capture ends with.
    area_pressed: Option<Instant>,
    /// `$XDG_RUNTIME_DIR/alpheus`, where the private files are.
    dir: PathBuf,
    /// `$XDG_STATE_HOME/alpheus`, where the page's choices are kept.
    state_dir: PathBuf,
    /// The speed and voice the page chose, read once at the start and only with read aloud on.
    held: Held,
    dictator: Dictator,
    /// The reading in progress, if any; its children are on the loop only while it runs.
    reading: Option<Reading>,
    /// Gives each child of a reading its generation.
    generations: std::cell::Cell<u64>,
    /// The one deadline: the dictation's cap while it records, a note's end.
    timer: DeadlineTimer,
    /// The pill's surface while a view shows (`surface.rs`); dropped with its pool when none is left.
    pub(super) pill: Option<surface::OpenPill>,
    /// The pill was refused (no pool, no buffer) and logged for this view: not again at each sync.
    pill_refused: bool,
}

/// What the state file holds, ranked against `config`; a stale voice is logged once, here. The
/// file is read only while read aloud is on: off, nothing is touched. A file that is not ours is
/// ignored and said once; one too large or unreadable reads as nothing.
fn load_held(config: &VoiceConfig, state_dir: &std::path::Path) -> Held {
    if !config.reads() {
        return Held::default();
    }
    let saved = match alpheus_base::state_file::read_voice(state_dir) {
        alpheus_base::state_file::PrivateRead::Bytes(bytes) => settings::parse(&bytes),
        alpheus_base::state_file::PrivateRead::NotOurs => {
            log("voice: state not ours");
            settings::Saved::default()
        }
        _ => settings::Saved::default(),
    };
    let held = Held::from(&saved, config);
    if held.stale {
        log("voice: saved voice not offered");
    }
    held
}

/// Which child a pidfd is for; the generation (in the watch) drops a stale end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Who {
    Recorder,
    Recogniser,
    Typer,
    Copier,
    /// The reading's engine, fed or one run per sentence.
    Engine,
    /// The reading's player.
    Player,
}

/// A watched child of the feature: the handle (dropped: killed and reaped) and its pidfd's watch.
pub(super) struct Running {
    pub child: Box<dyn Watched>,
    pub who: Who,
    pub generation: u64,
    pub token: Option<RegistrationToken>,
}

impl VoiceApp {
    /// `[voice] max_seconds` changed (the control center): the next recording stops at it.
    pub(crate) fn set_max_seconds(&mut self, seconds: u32) {
        self.config.max_seconds = seconds;
        self.dictator.set_max(seconds);
    }

    pub(crate) fn new(config: &VoiceConfig) -> VoiceApp {
        VoiceApp::in_dirs(config, alpheus_common::paths::runtime_dir().join("alpheus"), alpheus_common::paths::state_dir())
    }

    /// As `new`, with the private folder and the state folder given (the tests').
    fn in_dirs(config: &VoiceConfig, dir: PathBuf, state_dir: PathBuf) -> VoiceApp {
        let held = load_held(config, &state_dir);
        VoiceApp {
            config: config.clone(),
            note: None,
            note_until: None,
            no_protocol_logged: false,
            lexicon_skip_logged: false,
            area_pressed: None,
            dir,
            state_dir,
            held,
            dictator: Dictator::new(config),
            reading: None,
            generations: std::cell::Cell::new(0),
            timer: DeadlineTimer::new(),
            pill: None,
            pill_refused: false,
        }
    }

    /// The moment the one timer is for: the dictation's cap or stop limit, or a note's end.
    fn deadline(&self) -> Option<Instant> {
        [self.dictator.cap(), self.dictator.stop_by(), self.note_until.filter(|_| self.note.is_some())].into_iter().flatten().min()
    }

    /// Whether a refused pill is to be logged: once per view, not at every sync.
    pub(super) fn refusal_to_log(&mut self) -> bool {
        !std::mem::replace(&mut self.pill_refused, true)
    }

    /// The view is gone: a later refusal is logged afresh.
    pub(super) fn refusal_forgotten(&mut self) {
        self.pill_refused = false;
    }

    /// The note goes once its end is reached (the one timer's callback).
    fn expire_note(&mut self, now: Instant) {
        if self.note_until.is_some_and(|t| t <= now) {
            self.note = None;
            self.note_until = None;
        }
    }

    /// What a step asked, for the state it can reach alone: the note, with its end.
    fn settle_note(&mut self, out: &Out) {
        if let Some(note) = out.note {
            self.show_note(note);
        }
    }

    /// Shows `note` until its end: the one way a note is set, so none stays on screen for good.
    fn show_note(&mut self, note: Note) {
        self.note = Some(note);
        self.note_until = Some(Instant::now() + note.lasts());
    }

    /// The lexicon of `[voice] lexicon`, if set and readable; else the reading goes on without it.
    fn lexicon(&mut self) -> Option<Lexicon> {
        let path = alpheus_common::toggle_state::expand(&self.config.lexicon, &|k| std::env::var_os(k))?;
        load_lexicon(&path).map_err(|_| self.lexicon_skip_to_log().then(|| log("voice: lexicon skipped"))).ok()
    }

    /// The stamp of an area's text: the key press that asked for it, not the end of the capture.
    pub(crate) fn area_stamp(&mut self) -> Instant {
        self.area_pressed.take().unwrap_or_else(Instant::now)
    }

    /// Whether the skipped lexicon is to be logged: once, not at every key.
    fn lexicon_skip_to_log(&mut self) -> bool {
        !std::mem::replace(&mut self.lexicon_skip_logged, true)
    }

    /// The sentences of a text to read with the lexicon applied (a selection, an area, the sample).
    fn prepared(&mut self, text: String) -> Vec<String> {
        let lexicon = self.lexicon();
        self.sentences_of(text, lexicon.as_ref())
    }

    /// The sentences of a text to read, the text wiped; nothing to read leaves the note.
    fn sentences_of(&mut self, mut text: String, lexicon: Option<&Lexicon>) -> Vec<String> {
        let sentences = prepare(&text, lexicon);
        wipe(&mut text);
        if sentences.is_empty() {
            self.show_note(Note::NothingToRead);
        }
        sentences
    }

    #[allow(dead_code)] // the tests read it
    pub(crate) fn note(&self) -> Option<Note> {
        self.note
    }

    /// What the pill shows: a dictation, else a reading, else a note.
    pub(crate) fn view(&self) -> Option<PillView> {
        self.dictator
            .view()
            .map(|d| match d {
                DictView::Recording => PillView::Recording,
                DictView::Transcribing => PillView::Transcribing,
            })
            .or_else(|| self.reading.as_ref().map(|r| PillView::Reading(r.view())))
            .or(self.note.map(PillView::Note))
    }

    fn state(&self) -> State {
        State {
            reads: self.config.reads(),
            dictates: self.config.dictates(),
            reading: self.reading.is_some(),
            dictating: self.dictator.running(),
            speed_at: self.config.speed_at(),
        }
    }

    /// The answer to `request`: the refusal's words, or Done. Pure; the verbs' effects come with
    /// their tasks.
    pub(crate) fn answer(&self, request: &Request) -> Reply {
        let verb = match request {
            Request::Read(v) => Verb::Read(*v),
            Request::Dictate(v) => Verb::Dictate(*v),
            _ => return Reply::Error("not a voice request".into()),
        };
        match verdict(verb, &self.state()) {
            Ok(()) => Reply::Done,
            Err(text) => Reply::Error(text.into()),
        }
    }
}

/// `alpheus-launch --read` and `--dictate` (`shell/socket/glue/mod.rs`): the answer, and for the
/// read key the selection's read. Without a data-control protocol it says so once, in fixed words.
///
/// Guarded as the other verbs are: a panic reads the user's text right here, so it is caught and
/// answered with a fixed word, never its message.
pub(crate) fn request(app: &mut App, request: &Request) -> Reply {
    let reply = guard(|| answer_request(app, request));
    sync_timer(app);
    surface::sync(app);
    reply
}

/// `f`'s reply, or a fixed error when it panicked.
fn guard(f: impl FnOnce() -> Reply) -> Reply {
    crate::shell::guard::guarded("voice verb", f).unwrap_or_else(|| Reply::Error("voice failed".into()))
}

fn answer_request(app: &mut App, request: &Request) -> Reply {
    match request {
        Request::VoiceSettings => return app.voice.settings_reply(),
        Request::VoiceSet(to) => return app.voice.set(to),
        _ => {}
    }
    let reply = app.voice.answer(request);
    if reply != Reply::Done {
        return reply;
    }
    match request {
        Request::Read(ReadVerb::Area) => return read_area(app),
        Request::Read(ReadVerb::Selection) => read_selection(app),
        Request::Read(ReadVerb::Sample) => read_sample(app),
        Request::Read(verb) => read::verb(app, *verb),
        Request::Dictate(verb) => dictate_verb(app, *verb),
        _ => {}
    }
    reply
}

/// `--read selection`: the key stops the reading going unless a newer selection replaces it;
/// else the selection is read.
fn read_selection(app: &mut App) {
    let newest = crate::features::clipboard::control::newest_for_voice(app);
    if app.voice.key_act(newest) == KeyAct::Stop {
        read::stop(app);
    } else if !crate::features::clipboard::control::read_for_voice(app) {
        if app.clipboard.is_none() && !std::mem::replace(&mut app.voice.no_protocol_logged, true) {
            log("voice: no data-control protocol; the selection is not read");
        }
        app.voice.show_note(Note::NothingToRead);
    }
}

/// `--read sample`: the configured sentence, read like a selection (the lexicon, the saved speed and
/// voice), replacing a reading in progress.
fn read_sample(app: &mut App) {
    let text = app.voice.config.sample.clone();
    read_text(app, Source::Sample(Instant::now()), text);
}

/// `--read area`: the capture flow with the reading goal; refused as `--capture ocr` is.
fn read_area(app: &mut App) -> Reply {
    match plan_read(app.screencopy.is_some(), crate::features::captures::tools_named(&app.bar.config.captures)) {
        Plan::Capture(job) => {
            read::stop(app);
            app.voice.area_pressed = Some(Instant::now());
            app.capture_guarded("verb", |app| app.capture_begin(job));
            Reply::Done
        }
        Plan::Refuse(why) => Reply::Error(why.text().into()),
        Plan::Select | Plan::Stop => Reply::Done,
    }
}

impl Drop for VoiceApp {
    /// Every child killed and reaped, every private file removed, every text wiped.
    fn drop(&mut self) {
        self.read_shutdown();
        self.dictator.shutdown(&self.dir);
    }
}

/// `--dictate`, on the App: the executor, the copy command of `launcher.toml` (read when a text
/// needs it), then the glue of the step.
fn dictate_verb(app: &mut App, verb: DictateVerb) {
    app.voice.note = None;
    step(app, |voice, exec, copy| voice.dictate(exec, copy, verb));
}

/// The cap's deadline, the stop limit or a note's end (the one timer).
///
/// Guarded as the verbs are: a panic is caught and logged as a fixed word, the dictation is given
/// up (never left in Stopping or Typing), the timer stays disarmed and the note goes (the next
/// key starts afresh).
fn due(app: &mut App, now: Instant) {
    app.voice.timer.fired();
    if !timer_guard(|| due_step(app, now)) {
        give_up_after_panic(app);
        app.voice.note = None;
        app.voice.note_until = None;
    }
    surface::sync(app);
}

/// Whether `f` ran to its end; a panic is caught (the daemon goes on).
fn timer_guard(f: impl FnOnce()) -> bool {
    crate::shell::guard::guarded("voice timer", f).is_some()
}

fn due_step(app: &mut App, now: Instant) {
    app.voice.expire_note(now);
    if app.voice.dictator.cap().is_some_and(|t| t <= now) {
        step(app, |voice, exec, copy| voice.dictate_cap(exec, copy));
    } else if app.voice.dictator.stop_by().is_some_and(|t| t <= now) {
        step(app, |voice, exec, copy| voice.dictate_stop_limit(exec, copy));
    } else {
        sync_timer(app);
    }
}

/// A watched child's pidfd turned readable. Guarded as the verbs are: a panic removes the watch.
fn child_ended(app: &mut App, who: Who, generation: u64) -> PostAction {
    let mut ran = false;
    let post = child_guard(|| {
        let mut ready = None;
        step(app, |voice, exec, copy| match voice.dictate_ready(exec, copy, who, generation) {
            Ready::Ended(out) => {
                ready = Some(true);
                out
            }
            Ready::Pending => {
                ready = Some(false);
                Out::default()
            }
            Ready::Stale => Out::default(),
        });
        ran = true;
        if ready == Some(false) { PostAction::Continue } else { PostAction::Remove }
    });
    if !ran {
        give_up_after_panic(app);
    }
    post
}

/// The dictation given up after a caught panic, best effort and itself guarded: a step that
/// panicked may have left it in Stopping or Typing, with no child left to end it.
fn give_up_after_panic(app: &mut App) {
    crate::shell::guard::guarded("voice give up", || step(app, |voice, exec, copy| voice.dictate_give_up(exec, copy)));
}

/// `f`'s answer, or `Remove` when it panicked (a watch that cannot be trusted goes).
fn child_guard(f: impl FnOnce() -> PostAction) -> PostAction {
    crate::shell::guard::guarded("voice child", f).unwrap_or(PostAction::Remove)
}

/// Runs one step of the dictation, then its glue: a watch removed, the new child's pidfd put on
/// the loop (one that cannot be watched is given up), the note, the notice, the timer.
fn step(app: &mut App, run: impl FnOnce(&mut VoiceApp, &dyn alpheus_common::exec::Executor, &dyn Fn() -> Vec<String>) -> Out) {
    let exec = app.exec.clone();
    // The saved launcher keys, taken once: the closure outlives the borrow the steps below need.
    let saved = app.settings.saved.launcher.clone();
    let copy = || crate::features::launcher::read_config(&alpheus_common::paths::config_dir(), &saved, &mut |_| {}).copy;
    let mut out = run(&mut app.voice, exec.as_ref(), &copy);
    if let (Some(handle), Some(token)) = (app.loop_handle.as_ref(), out.unwatch.take()) {
        handle.remove(token);
    }
    if out.started && !watch(app) {
        log("voice: child could not be watched");
        let more = app.voice.dictate_give_up(exec.as_ref(), &copy);
        out.failed |= more.failed;
        out.note = more.note.or(out.note);
    }
    read::settle(app, std::mem::take(&mut out.read));
    app.voice.settle_note(&out);
    if out.failed {
        dictate::failed(app);
    }
    sync_timer(app);
    surface::sync(app);
}

fn sync_timer(app: &mut App) {
    let deadline = app.voice.deadline();
    app.voice.timer.sync_opt(app.loop_handle.as_ref(), deadline, due);
}

/// Puts the running child's pidfd on the loop: readable once it ended, quiet until then.
fn watch(app: &mut App) -> bool {
    let (Some(handle), Some(run)) = (app.loop_handle.clone(), app.voice.dictator.running_child()) else { return false };
    let Some(fd) = run.child.exit_fd() else { return false };
    run.token = watch_pidfd(&handle, fd, run.who, run.generation);
    run.token.is_some()
}

/// The reading's child of `who`: its pidfd on the loop, and a fed engine's answers.
fn watch_read(app: &mut App, who: Who) -> bool {
    let Some(handle) = app.loop_handle.clone() else { return false };
    let Some((fd, generation, answers)) = app.voice.reading.as_ref().and_then(|r| r.watch_of(who)) else { return false };
    let token = watch_pidfd(&handle, fd, who, generation);
    let wanted = answers.is_some();
    let answers = answers.and_then(|fd| {
        let source = Generic::new(fd, Interest::READ, Mode::Level);
        handle.insert_source(source, move |_, _, app: &mut App| Ok(read::engine_said(app, generation))).ok()
    });
    // A fed engine's answers not watched would be waited for for ever: the reading fails.
    let watched = token.is_some() && (!wanted || answers.is_some());
    if let Some(r) = app.voice.reading.as_mut() {
        r.set_tokens(who, token, answers);
    }
    watched
}

fn watch_pidfd(
    handle: &smithay_client_toolkit::reexports::calloop::LoopHandle<'static, App>,
    fd: std::os::fd::OwnedFd,
    who: Who,
    generation: u64,
) -> Option<RegistrationToken> {
    let source = Generic::new(fd, Interest::READ, Mode::Level);
    handle
        .insert_source(source, move |_, _, app: &mut App| match who {
            Who::Engine | Who::Player => Ok(read::child_ended(app, who, generation)),
            _ => Ok(child_ended(app, who, generation)),
        })
        .ok()
}

impl VoiceApp {
    fn with_cx<R>(
        &mut self,
        exec: &dyn alpheus_common::exec::Executor,
        copy_source: &dyn Fn() -> Vec<String>,
        f: impl FnOnce(&mut Dictator, &Cx) -> R,
    ) -> R {
        let cx = Cx { exec, dir: &self.dir, config: &self.config, copy_source, copy: std::cell::OnceCell::new() };
        f(&mut self.dictator, &cx)
    }

    /// A dictation verb; the key while idle stops a reading first.
    fn dictate(&mut self, exec: &dyn alpheus_common::exec::Executor, copy: &dyn Fn() -> Vec<String>, verb: DictateVerb) -> Out {
        let rcx = read::ReadCx {
            exec,
            dir: &self.dir,
            config: &self.config,
            generations: &self.generations,
            speed: self.held.speed(&self.config),
            voice: None,
        };
        let cx = Cx { exec, dir: &self.dir, config: &self.config, copy_source: copy, copy: std::cell::OnceCell::new() };
        let mut stopped = read::ReadOut::default();
        let reading = &mut self.reading;
        let mut out = self.dictator.verb(&cx, verb, &mut || stopped = read::stop_reading(reading, &rcx));
        out.read = stopped;
        out
    }

    fn dictate_cap(&mut self, exec: &dyn alpheus_common::exec::Executor, copy: &dyn Fn() -> Vec<String>) -> Out {
        self.with_cx(exec, copy, |d, cx| d.cap_reached(cx))
    }

    fn dictate_stop_limit(&mut self, exec: &dyn alpheus_common::exec::Executor, copy: &dyn Fn() -> Vec<String>) -> Out {
        self.with_cx(exec, copy, |d, cx| d.stop_limit_reached(cx))
    }

    fn dictate_ready(
        &mut self,
        exec: &dyn alpheus_common::exec::Executor,
        copy: &dyn Fn() -> Vec<String>,
        who: Who,
        generation: u64,
    ) -> Ready {
        self.with_cx(exec, copy, |d, cx| d.child_ready(cx, who, generation))
    }

    fn dictate_give_up(&mut self, exec: &dyn alpheus_common::exec::Executor, copy: &dyn Fn() -> Vec<String>) -> Out {
        self.with_cx(exec, copy, |d, cx| d.give_up(cx))
    }
}

/// A text to read aloud, from the selection or an area: split, the lexicon applied, the text
/// wiped, then handed to the reading.
pub(crate) fn read_text(app: &mut App, source: Source, text: String) {
    let sentences = app.voice.prepared(text);
    if !sentences.is_empty() {
        read::begin(app, source, sentences);
    }
    sync_timer(app);
    surface::sync(app);
}

#[cfg(test)]
mod tests;
