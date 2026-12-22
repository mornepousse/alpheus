//! The reading, wired: carries out the queue's `Act`s (`reader/mod.rs`) with watched children. One engine
//! per reading when `[voice] tts` holds `{dir}` (a fed program: a sentence a line in, a WAV path a
//! line out), or one run per sentence with `{out}`; one player at a time. Every child is a watched
//! handle with its pidfd on the loop (`app.rs`), and a fed engine's answers on the loop only while
//! its reading runs.
//!
//! Never:
//! - leave a child alive past its reading: every end ends both (`end_engine`, `end_player`), and
//!   the drop of the feature kills what is left;
//! - end a paused player without waking it first: `end_player` resumes, then terminates;
//! - play a file the engine named outside its own folder (`answer_path`);
//! - put a sentence in an argv, a log or a notice: it reaches the engine by standard input only.

use super::super::argv::fill;
use super::super::files::{answer_path, make_reading_dir, remove_reading_dir, voice_wav};
use super::super::reader::{Act, Reader};
use super::super::settings::saveable;
use super::super::{Feed, KeyAct, Speed, SpeedAt, VoiceConfig, on_read_key};
use super::dictate::start;
use super::{Running, Source, VoiceApp, Who};
use crate::wayland::App;
use alpheus_base::log::write as log;
use alpheus_base::state_file::{remove_private, write_private};
use alpheus_common::exec::{Executor, Fed, Replies, Watched, WatchedInput};
use alpheus_common::launcher_ipc::ReadVerb;
use alpheus_common::launcher_ipc::wipe;
use alpheus_config::config::VoiceArg;
use smithay_client_toolkit::reexports::calloop::{PostAction, RegistrationToken};
use std::cell::Cell;
use std::collections::VecDeque;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// What a step needs from outside: the executor, the private folder, the configuration and the
/// counter that gives each child its generation.
pub(in crate::features::voice) struct ReadCx<'a> {
    pub exec: &'a dyn Executor,
    pub dir: &'a Path,
    pub config: &'a VoiceConfig,
    pub generations: &'a Cell<u64>,
    /// The speed a reading starts at: the saved one, else `[voice] speed`.
    pub speed: Speed,
    /// The voice `{voice}` is replaced by, when `[voice] voices` is set.
    pub voice: Option<&'a VoiceArg>,
}

impl ReadCx<'_> {
    fn next(&self) -> u64 {
        self.generations.set(self.generations.get() + 1);
        self.generations.get()
    }
}

/// What a step asks of the glue.
#[derive(Default)]
pub(in crate::features::voice) struct ReadOut {
    /// Watches to take off the loop (their child ended or was replaced).
    pub unwatch: Vec<RegistrationToken>,
    /// Children started: their pidfds (and a fed engine's answers) go on the loop.
    pub watch: Vec<Who>,
    /// The reading failed: the notice and the log line.
    pub failed: bool,
    /// The reading is over and dropped.
    pub finished: bool,
    /// The speed the pill stepped to, to be kept now that the reading is over.
    pub save: Option<Speed>,
}

/// The engine of a reading: a fed program, or the run of one sentence.
enum Child {
    Fed(Box<dyn Fed>),
    Run(Box<dyn Watched>),
}

impl Child {
    fn watched(&mut self) -> &mut dyn Watched {
        match self {
            Child::Fed(f) => &mut **f,
            Child::Run(r) => &mut **r,
        }
    }
}

struct Engine {
    child: Child,
    generation: u64,
    /// Its pidfd's watch.
    token: Option<RegistrationToken>,
    /// A fed engine's answers' watch.
    answers: Option<RegistrationToken>,
}

/// A reading in progress: the queue and what it runs.
pub(in crate::features::voice) struct Reading {
    reader: Reader,
    engine: Option<Engine>,
    player: Option<Running>,
    /// The sentence the player plays.
    playing: usize,
    /// A fed engine's answers, by sentence.
    wavs: Vec<Option<PathBuf>>,
    /// A fed engine's folder.
    folder: Option<PathBuf>,
    source: Source,
    /// The pill stepped the speed since the reading began or since the last reset or speed set: its end keeps it.
    stepped: bool,
}

impl Source {
    fn at(self) -> Instant {
        match self {
            Source::Selection(t) | Source::Area(t) | Source::Sample(t) => t,
        }
    }
}

/// A fed program started from a split argv.
fn start_fed(exec: &dyn Executor, argv: &[String]) -> Option<Box<dyn Fed>> {
    let (program, args) = argv.split_first()?;
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    exec.spawn_fed(program, &args).ok()
}

impl Reading {
    /// A reset or a speed from the page: a step made before it is not to be saved at the end.
    pub fn rebase(&mut self) {
        self.stepped = false;
    }

    /// The speed this reading ended on, when a step brought it off `held` (the speed in effect).
    fn speed_to_save(&self, held: Speed) -> Option<Speed> {
        let speed = saveable(self.reader.speed());
        (self.stepped && speed != saveable(held)).then_some(speed)
    }

    pub fn view(&self) -> super::super::reader::ReadView {
        self.reader.view()
    }

    /// The generation of the child of `who` now running.
    #[cfg(test)]
    pub fn generation_of(&self, who: Who) -> Option<u64> {
        match who {
            Who::Engine => self.engine.as_ref().map(|e| e.generation),
            Who::Player => self.player.as_ref().map(|p| p.generation),
            _ => None,
        }
    }

    /// Whether the child of `who` is still there to watch.
    pub fn has(&self, who: Who) -> bool {
        match who {
            Who::Engine => self.engine.is_some(),
            Who::Player => self.player.is_some(),
            _ => false,
        }
    }

    /// What the glue needs to watch the child of `who`: its pidfd, its generation, and a fed
    /// engine's answers.
    pub fn watch_of(&self, who: Who) -> Option<(OwnedFd, u64, Option<OwnedFd>)> {
        match who {
            Who::Engine => {
                let e = self.engine.as_ref()?;
                // A fed engine whose answers cannot be watched would be waited for for ever.
                let answers = match &e.child {
                    Child::Fed(f) => Some(f.reply_fd()?),
                    Child::Run(_) => None,
                };
                let fd = match &e.child {
                    Child::Fed(f) => f.exit_fd(),
                    Child::Run(r) => r.exit_fd(),
                }?;
                Some((fd, e.generation, answers))
            }
            Who::Player => self.player.as_ref().and_then(|p| Some((p.child.exit_fd()?, p.generation, None))),
            _ => None,
        }
    }

    /// The watches the glue made, kept to be removed with the child.
    pub fn set_tokens(&mut self, who: Who, token: Option<RegistrationToken>, answers: Option<RegistrationToken>) {
        match who {
            Who::Engine => {
                if let Some(e) = self.engine.as_mut() {
                    (e.token, e.answers) = (token, answers);
                }
            }
            Who::Player => {
                if let Some(p) = self.player.as_mut() {
                    p.token = token;
                }
            }
            _ => {}
        }
    }

    fn carry(&mut self, cx: &ReadCx, acts: Vec<Act>, out: &mut ReadOut) {
        let mut queue: VecDeque<Act> = acts.into();
        while let Some(act) = queue.pop_front() {
            let more = self.act(cx, act, out);
            queue.extend(more);
        }
    }

    fn act(&mut self, cx: &ReadCx, act: Act, out: &mut ReadOut) -> Vec<Act> {
        match act {
            Act::StartEngine => self.start_engine(cx, out),
            Act::Synth(n) => self.synth(cx, n, out),
            Act::CloseInput => {
                if let Some(Engine { child: Child::Fed(fed), .. }) = self.engine.as_mut() {
                    fed.close_input();
                }
                Vec::new()
            }
            Act::Play(n) => self.play(cx, n, out),
            Act::PausePlayer => {
                if let Some(p) = self.player.as_mut() {
                    p.child.pause();
                }
                Vec::new()
            }
            Act::ResumePlayer => {
                if let Some(p) = self.player.as_mut() {
                    p.child.resume();
                }
                Vec::new()
            }
            Act::EndEngine => {
                self.end_engine(out);
                Vec::new()
            }
            Act::EndPlayer => {
                self.end_player(out);
                Vec::new()
            }
            Act::Remove(n) => {
                self.remove(cx.dir, n);
                Vec::new()
            }
            Act::Failed => {
                out.failed = true;
                vec![Act::Finished]
            }
            Act::Finished => {
                self.end_engine(out);
                self.end_player(out);
                self.remove_folder(cx.dir);
                out.finished = true;
                Vec::new()
            }
        }
    }

    /// `Lines`: the folder made, the engine started on it.
    fn start_engine(&mut self, cx: &ReadCx, out: &mut ReadOut) -> Vec<Act> {
        let Ok(folder) = make_reading_dir(cx.dir) else { return self.reader.fail() };
        self.folder = Some(folder.clone());
        let Some(child) = start_fed(cx.exec, &fill(&cx.config.tts, None, None, Some(&folder), None, cx.voice)) else {
            return self.reader.fail();
        };
        self.engine = Some(Engine { child: Child::Fed(child), generation: cx.next(), token: None, answers: None });
        out.watch.push(Who::Engine);
        Vec::new()
    }

    /// Sentence `n` to the engine: a line written, or a run started.
    fn synth(&mut self, cx: &ReadCx, n: usize, out: &mut ReadOut) -> Vec<Act> {
        if cx.config.feed() == Feed::Lines {
            let sent = match self.engine.as_mut() {
                Some(Engine { child: Child::Fed(fed), .. }) => fed.send(self.reader.sentence(n).as_bytes()).is_ok(),
                _ => false,
            };
            return if sent { Vec::new() } else { self.reader.fail() };
        }
        let wav = cx.dir.join(voice_wav(n));
        let speed = (cx.config.speed_at() == SpeedAt::Engine).then(|| self.reader.speed());
        let input = WatchedInput::Bytes(self.reader.sentence(n).as_bytes());
        let started = write_private(cx.dir, &voice_wav(n), b"")
            .ok()
            .and_then(|()| start(cx.exec, &fill(&cx.config.tts, Some(&wav), None, None, speed, cx.voice), Some(input), None));
        match started {
            Some(child) => {
                self.engine = Some(Engine { child: Child::Run(child), generation: cx.next(), token: None, answers: None });
                out.watch.push(Who::Engine);
                Vec::new()
            }
            None => self.reader.fail(),
        }
    }

    /// Sentence `n` played: the player started.
    fn play(&mut self, cx: &ReadCx, n: usize, out: &mut ReadOut) -> Vec<Act> {
        let file = self.wavs.get(n).cloned().flatten().unwrap_or_else(|| cx.dir.join(voice_wav(n)));
        let speed = (cx.config.speed_at() == SpeedAt::Player).then(|| self.reader.speed());
        let Some(child) = start(cx.exec, &fill(&cx.config.player, None, Some(&file), None, speed, None), None, None) else {
            return self.reader.fail();
        };
        self.end_player(out);
        self.player = Some(Running { child, who: Who::Player, generation: cx.next(), token: None });
        self.playing = n;
        out.watch.push(Who::Player);
        Vec::new()
    }

    /// The engine ended by us: asked to end, dropped (killed and reaped), its watches to go.
    fn end_engine(&mut self, out: &mut ReadOut) {
        if let Some(mut e) = self.engine.take() {
            out.unwatch.extend(e.token.take().into_iter().chain(e.answers.take()));
            e.child.watched().terminate();
        }
    }

    /// The player ended by us: woken first (a stopped process does not act on SIGTERM), asked to
    /// end, dropped.
    fn end_player(&mut self, out: &mut ReadOut) {
        if let Some(mut p) = self.player.take() {
            out.unwatch.extend(p.token.take());
            p.child.resume();
            p.child.terminate();
        }
    }

    /// The file of sentence `n` removed.
    fn remove(&mut self, dir: &Path, n: usize) {
        match self.wavs.get_mut(n).and_then(Option::take) {
            Some(path) => {
                let _ = std::fs::remove_file(path);
            }
            None if self.folder.is_none() => {
                let _ = remove_private(dir, &voice_wav(n));
            }
            None => {}
        }
    }

    fn remove_folder(&mut self, dir: &Path) {
        if self.folder.take().is_some() {
            remove_reading_dir(dir);
        }
    }

    /// The reading ended by us (a stop, a replacement): children ended, files removed.
    fn halt(&mut self, cx: &ReadCx, out: &mut ReadOut) {
        let acts = self.reader.stop();
        self.carry(cx, acts, out);
    }

    /// The daemon stops: the children killed and reaped (their drops), the files removed.
    fn shutdown(&mut self, dir: &Path) {
        for act in self.reader.stop() {
            if let Act::Remove(n) = act {
                self.remove(dir, n);
            }
        }
        self.engine = None;
        self.player = None;
        self.remove_folder(dir);
    }

    /// A fed engine's answers, read now: each a WAV of its folder, or the failure. Whether the
    /// output is still open.
    fn drain(&mut self, cx: &ReadCx, out: &mut ReadOut) -> bool {
        let mut lines = Vec::new();
        let state = match self.engine.as_mut() {
            Some(Engine { child: Child::Fed(fed), .. }) => fed.replies(&mut lines),
            _ => return false,
        };
        for line in lines {
            let Some(n) = self.reader.awaited() else {
                let acts = self.reader.fail();
                self.carry(cx, acts, out);
                break;
            };
            let path = self.folder.as_deref().and_then(|folder| answer_path(folder, &line));
            if let Some(slot) = self.wavs.get_mut(n) {
                slot.clone_from(&path);
            }
            let acts = self.reader.synth_ended(n, path.is_some());
            self.carry(cx, acts, out);
        }
        if state == Replies::TooLong {
            let acts = self.reader.fail();
            self.carry(cx, acts, out);
        }
        state == Replies::Open
    }

    /// The fed engine's output turned readable. `Continue` while there is more to wait for.
    fn answers(&mut self, cx: &ReadCx, generation: u64, out: &mut ReadOut) -> PostAction {
        let Some(engine) = self.engine.as_mut().filter(|e| e.generation == generation) else { return PostAction::Remove };
        // The loop removes this watch on our answer (never removed twice); put back to go on.
        let own = engine.answers.take();
        let open = self.drain(cx, out);
        match self.engine.as_mut().filter(|e| e.generation == generation) {
            Some(e) if open => {
                e.answers = own;
                PostAction::Continue
            }
            _ => PostAction::Remove,
        }
    }

    /// A pidfd turned readable: the child of `who` ended, or has not yet.
    fn child_ready(&mut self, cx: &ReadCx, who: Who, generation: u64, out: &mut ReadOut) -> PostAction {
        match who {
            Who::Engine => self.engine_ready(cx, generation, out),
            Who::Player => self.player_ready(cx, generation, out),
            _ => PostAction::Remove,
        }
    }

    fn player_ready(&mut self, cx: &ReadCx, generation: u64, out: &mut ReadOut) -> PostAction {
        let Some(run) = self.player.as_mut().filter(|p| p.generation == generation) else { return PostAction::Remove };
        let Some(code) = run.child.try_exit() else { return PostAction::Continue };
        // The loop removes this watch on our answer: it must not be removed again.
        self.player = None;
        let acts = self.reader.player_ended(self.playing, code == Some(0));
        self.carry(cx, acts, out);
        PostAction::Remove
    }

    fn engine_ready(&mut self, cx: &ReadCx, generation: u64, out: &mut ReadOut) -> PostAction {
        let Some(engine) = self.engine.as_mut().filter(|e| e.generation == generation) else { return PostAction::Remove };
        let Some(code) = engine.child.watched().try_exit() else { return PostAction::Continue };
        // The loop removes this watch on our answer: it must not be removed again.
        engine.token = None;
        // An answer still in the pipe is read before the end is judged.
        self.drain(cx, out);
        let Some(mut gone) = self.engine.take().filter(|e| e.generation == generation) else { return PostAction::Remove };
        out.unwatch.extend(gone.answers.take());
        let acts = match gone.child {
            Child::Fed(_) => self.reader.engine_ended(),
            Child::Run(_) => self.run_ended(cx, code == Some(0)),
        };
        self.carry(cx, acts, out);
        PostAction::Remove
    }

    /// A sentence's run ended: its WAV is there, or it failed.
    fn run_ended(&mut self, cx: &ReadCx, ok: bool) -> Vec<Act> {
        let Some(n) = self.reader.awaited() else { return Vec::new() };
        let made = std::fs::symlink_metadata(cx.dir.join(voice_wav(n))).is_ok_and(|m| m.is_file() && m.len() > 0);
        self.reader.synth_ended(n, ok && made)
    }
}

impl VoiceApp {
    /// The reading, its engine and player given what they need from `self` (a slot to fill).
    fn with_read<R>(&mut self, exec: &dyn Executor, f: impl FnOnce(&mut Option<Reading>, &ReadCx) -> R) -> R {
        let voice = self.held.voice(&self.config).and_then(|i| self.config.voice_arg(i));
        let cx = ReadCx {
            exec,
            dir: &self.dir,
            config: &self.config,
            generations: &self.generations,
            speed: self.held.speed(&self.config),
            voice: voice.as_ref(),
        };
        f(&mut self.reading, &cx)
    }

    /// What the read key does with a selection that arrived at `newest`.
    pub(in crate::features::voice) fn key_act(&self, newest: Option<Instant>) -> KeyAct {
        on_read_key(self.reading.as_ref().map(|r| r.source.at()), newest)
    }

    /// A reading begun with `sentences`, the one going (a replacement) ended first.
    pub(in crate::features::voice) fn read_begin(&mut self, exec: &dyn Executor, source: Source, mut sentences: Vec<String>) -> ReadOut {
        if self.dictator.running() {
            // The microphone would record the voice: while dictating (recording or transcribing) a text that arrives late is dropped, wiped.
            sentences.iter_mut().for_each(wipe);
            return ReadOut::default();
        }
        let out = self.with_read(exec, |slot, cx| {
            let mut out = ReadOut::default();
            // The reading replaced keeps its pill speed, and the new one starts on it.
            let mut speed = cx.speed;
            if let Some(mut old) = slot.take() {
                out.save = old.speed_to_save(cx.speed);
                speed = out.save.unwrap_or(speed);
                old.halt(cx, &mut out);
            }
            out.finished = false;
            let (reader, acts) = Reader::start(sentences, speed, cx.config.speed_at(), cx.config.feed());
            let wavs = vec![None; reader.view().of];
            let mut reading = Reading { reader, engine: None, player: None, playing: 0, wavs, folder: None, source, stepped: false };
            reading.carry(cx, acts, &mut out);
            if !out.finished {
                *slot = Some(reading);
            }
            out
        });
        self.saved(out)
    }

    /// `out`, its speed to keep kept: the pill's speed becomes the saved one when its reading ends.
    fn saved(&mut self, mut out: ReadOut) -> ReadOut {
        if let Some(speed) = out.save.take() {
            self.save_speed(speed);
        }
        out
    }

    /// `--read pause|faster|slower|next|stop`, and the stop of every other end.
    pub(in crate::features::voice) fn read_verb(&mut self, exec: &dyn Executor, verb: ReadVerb) -> ReadOut {
        let out = self.with_read(exec, |slot, cx| stop_or_step(slot, cx, verb));
        self.saved(out)
    }

    /// A child's pidfd turned readable.
    pub(in crate::features::voice) fn read_ended(&mut self, exec: &dyn Executor, who: Who, generation: u64) -> (PostAction, ReadOut) {
        let (post, out) = self.with_read(exec, |slot, cx| {
            let mut out = ReadOut::default();
            let post = slot.as_mut().map_or(PostAction::Remove, |r| r.child_ready(cx, who, generation, &mut out));
            drop_if_finished(slot, &mut out, cx.speed);
            (post, out)
        });
        (post, self.saved(out))
    }

    /// A fed engine's output turned readable.
    pub(in crate::features::voice) fn read_answers(&mut self, exec: &dyn Executor, generation: u64) -> (PostAction, ReadOut) {
        let (post, out) = self.with_read(exec, |slot, cx| {
            let mut out = ReadOut::default();
            let post = slot.as_mut().map_or(PostAction::Remove, |r| r.answers(cx, generation, &mut out));
            drop_if_finished(slot, &mut out, cx.speed);
            (post, out)
        });
        (post, self.saved(out))
    }

    /// The reading given up (a child that cannot be watched, a panic): the failure.
    pub(in crate::features::voice) fn read_fail(&mut self, exec: &dyn Executor) -> ReadOut {
        let out = self.with_read(exec, |slot, cx| {
            let mut out = ReadOut::default();
            if let Some(mut r) = slot.take() {
                out.save = r.speed_to_save(cx.speed);
                let acts = r.reader.fail();
                r.carry(cx, acts, &mut out);
                // Whatever the reader says (it may be over already), the reading goes: watches off,
                // children reaped, files removed.
                r.end_engine(&mut out);
                r.end_player(&mut out);
                r.shutdown(cx.dir);
                out.finished = true;
            }
            out
        });
        self.saved(out)
    }

    /// The daemon stops: the reading ended, its files removed.
    pub(in crate::features::voice) fn read_shutdown(&mut self) {
        if let Some(mut r) = self.reading.take() {
            r.shutdown(&self.dir);
        }
    }
}

/// The reading dropped once it is over; the speed it ended on is to be kept when the pill stepped it.
fn drop_if_finished(slot: &mut Option<Reading>, out: &mut ReadOut, held: Speed) {
    if out.finished {
        out.save = slot.take().and_then(|r| r.speed_to_save(held));
    }
}

fn stop_or_step(slot: &mut Option<Reading>, cx: &ReadCx, verb: ReadVerb) -> ReadOut {
    let mut out = ReadOut::default();
    if let Some(r) = slot.as_mut() {
        let before = r.reader.speed();
        let acts = match verb {
            ReadVerb::Pause => r.reader.toggle_pause(),
            ReadVerb::Faster => r.reader.step_speed(true),
            ReadVerb::Slower => r.reader.step_speed(false),
            ReadVerb::Next => r.reader.next(),
            ReadVerb::Stop => r.reader.stop(),
            ReadVerb::Selection | ReadVerb::Area | ReadVerb::Sample => Vec::new(),
        };
        r.stepped |= r.reader.speed() != before;
        r.carry(cx, acts, &mut out);
    }
    drop_if_finished(slot, &mut out, cx.speed);
    out
}

/// The dictation's key stops a reading first (the microphone would record the voice).
pub(super) fn stop_reading(slot: &mut Option<Reading>, cx: &ReadCx) -> ReadOut {
    stop_or_step(slot, cx, ReadVerb::Stop)
}

/// A text to read, the reading before it replaced.
pub(super) fn begin(app: &mut App, source: Source, sentences: Vec<String>) {
    step(app, |voice, exec| voice.read_begin(exec, source, sentences));
}

/// Stops a reading, if there is one (`--read stop`, `--read area`, the dictation's key).
pub(super) fn stop(app: &mut App) {
    verb(app, ReadVerb::Stop);
}

/// `--read pause|faster|slower|next|stop` on the App.
pub(super) fn verb(app: &mut App, verb: ReadVerb) {
    step(app, |voice, exec| voice.read_verb(exec, verb));
}

/// A step of the reading, then its glue.
fn step(app: &mut App, run: impl FnOnce(&mut VoiceApp, &dyn Executor) -> ReadOut) {
    let exec = app.exec.clone();
    let out = run(&mut app.voice, exec.as_ref());
    settle(app, out);
}

/// The glue of a step: watches removed, new children's pidfds on the loop (one that cannot be
/// watched gives the reading up), the notice.
pub(super) fn settle(app: &mut App, out: ReadOut) {
    if let Some(handle) = app.loop_handle.as_ref() {
        out.unwatch.into_iter().for_each(|token| handle.remove(token));
    }
    let mut broke = false;
    for who in out.watch {
        // A child that already ended (a later act of the same step) has nothing to watch.
        if app.voice.reading.as_ref().is_some_and(|r| r.has(who)) {
            broke |= !super::watch_read(app, who);
        }
    }
    if out.failed {
        failed(app);
    }
    if broke {
        log("voice: child could not be watched");
        step(app, |voice, exec| voice.read_fail(exec));
    }
    super::surface::sync(app);
}

/// The notice, in fixed words (as the dictation's).
fn failed(app: &mut App) {
    log("voice: reading failed");
    super::dictate::notify_critical(app, "Read aloud", "Reading failed");
}

/// A child's pidfd turned readable. Guarded as the verbs are: a panic gives the reading up.
pub(super) fn child_ended(app: &mut App, who: Who, generation: u64) -> PostAction {
    guarded(app, |app| {
        let exec = app.exec.clone();
        let (post, out) = app.voice.read_ended(exec.as_ref(), who, generation);
        settle(app, out);
        post
    })
}

/// A fed engine's output turned readable. Guarded the same way.
pub(super) fn engine_said(app: &mut App, generation: u64) -> PostAction {
    guarded(app, |app| {
        let exec = app.exec.clone();
        let (post, out) = app.voice.read_answers(exec.as_ref(), generation);
        settle(app, out);
        post
    })
}

/// `f`'s answer, or `Remove` and the reading given up when it panicked.
fn guarded(app: &mut App, f: impl FnOnce(&mut App) -> PostAction) -> PostAction {
    let mut ran = None;
    let post = super::child_guard(|| {
        let post = f(app);
        ran = Some(post);
        post
    });
    if ran.is_none() {
        crate::shell::guard::guarded("voice read give up", || step(app, |voice, exec| voice.read_fail(exec)));
    }
    post
}

#[cfg(test)]
mod tests;
