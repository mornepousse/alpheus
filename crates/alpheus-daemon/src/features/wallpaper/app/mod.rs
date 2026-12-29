//! The wallpaper on the daemon's state: a backdrop per output and the short-lived decode thread.
//!
//! It also says what a set's ending leads to.
//!
//! Never: decode on the loop's thread; keep the decoded image or a frame after its commit; log a file
//! name, the folder or a size; start a process but `then`.
//! See: docs/features/wallpaper.md ("How it is built")

mod choice;
mod thread;

use super::decode::decode;
use super::decode::refused::Refused;
use super::decode::size::Size;
use super::fill;
use super::job::Job;
use super::job::intent::Intent;
use super::job::purpose::{Purpose, after, repair};
use super::job::view::{View, refresh_wanted, sizes_to_paint, stranded};
use super::surface::{Backdrop, Frame};
use crate::features::wallpaper::app::choice::{
    DirChange, Start, Step, Walked, dir_change, home, next_choice, start_choice, startable_name,
};
use crate::features::wallpaper::app::thread::run_thread;
use crate::startup::mail::Mail;
use crate::wayland::App;
use alpheus_bar::launch::run::{self, RunContext};
use alpheus_base::files::images::resolve_dir;
use alpheus_base::files::state_file::save_wallpaper;
use alpheus_base::log::write as log;
use alpheus_common::exec::argv::Argv;
use alpheus_common::exec::executor::Executor;
use alpheus_common::exec::scope::spawner;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::paths;
use alpheus_config::launcher::launcher_config::{LauncherConfig, config_path};
use alpheus_config::wallpaper::{WallpaperConfig, parse_color};
use alpheus_launcher_kit::scan::ScanEnv;
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use smithay_client_toolkit::reexports::client::QueueHandle;
use smithay_client_toolkit::reexports::client::protocol::{wl_output::WlOutput, wl_shm::WlShm, wl_surface::WlSurface};
use smithay_client_toolkit::registry::SimpleGlobal;
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shm::Shm;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{SyncSender, sync_channel};

/// What reaches the loop from the decode thread.
pub enum WallpaperMail {
    /// One frame (XRGB8888, drawn by the thread into its shm pool; `None` when the pool could not be
    /// made) for a buffer size; the thread waits for the loop's go after it.
    Frame { generation: u64, size: Size, frame: Option<Frame> },
    /// The thread's ending, sent whatever way it ends.
    Done { generation: u64, outcome: Result<(), Refused> },
}

/// What the leaf asks of the root after an event: the decode thread to start, if any.
#[must_use]
#[derive(Debug, PartialEq)]
pub(crate) enum Out {
    Nothing,
    /// The scheduler handed this generation and intent back: `App::wallpaper_run` starts it
    /// (the thread and its `wl_shm` clone are the glue's).
    Run(u64, Intent),
    /// A `next` walked over an image the decode refuses: whether it reached another one, to tell
    /// the user, and the thread to start.
    Unreadable(bool, Option<(u64, Intent)>),
}

impl From<Option<(u64, Intent)>> for Out {
    fn from(next: Option<(u64, Intent)>) -> Out {
        next.map_or(Out::Nothing, |(generation, intent)| Out::Run(generation, intent))
    }
}

/// The wallpaper on the daemon's state: whether the feature is on, the colour, a backdrop per output.
#[derive(Default)]
pub(crate) struct Wallpaper {
    /// `[wallpaper] dir` is set: outputs get a backdrop.
    pub on: bool,
    /// The solid colour, `0xrrggbb`.
    pub color: u32,
    pub backdrops: Vec<Backdrop>,
    pub job: Job,
    /// The name last applied, for `--wallpaper next` and for the sizes that lack it.
    pub last: Option<Box<str>>,
    /// The `next` in flight, for a file the decode refuses.
    step: Step,
    /// The folder and `then` of the last set asked: what a thread's ending needs.
    dir: PathBuf,
    then: Option<Argv>,
    /// A set asked while no backdrop was configured: started by the first configure.
    waiting: Option<Intent>,
    /// The running thread's go-ahead channel; dropping it ends the thread at its next wait.
    gate: Option<SyncSender<()>>,
    /// The name the running thread paints.
    painting: Box<str>,
}

impl Wallpaper {
    /// An output went: its backdrop with it.
    pub(crate) fn output_gone(&mut self, output: &WlOutput) {
        self.backdrops.retain(|b| b.output != *output);
    }

    /// Whether `surface` is a backdrop's (checked by identity, before the bar's own handling).
    pub(crate) fn owns(&self, surface: &WlSurface) -> bool {
        self.backdrops.iter().any(|b| b.layer.wl_surface() == surface)
    }

    /// The compositor closed a backdrop: dropped, never recreated until its output comes again.
    pub(crate) fn closed(&mut self, surface: &WlSurface) {
        self.backdrops.retain(|b| b.layer.wl_surface() != surface);
        log("wallpaper: surface closed");
    }

    /// What each backdrop shows and its buffer size, for the job's scheduling.
    fn views(&self) -> Vec<View<'_>> {
        self.backdrops.iter().map(|b| view_of(b.buffer_size(), &b.shown)).collect()
    }

    /// Backdrop `i` painted with the colour.
    fn paint_color(&mut self, i: usize, shm: &Shm) {
        let color = self.color;
        if self.backdrops[i].paint_color(shm, color).is_err() {
            log("wallpaper: colour not painted");
        }
    }

    /// A backdrop's configure: the logical size kept (0 means the client's choice, which a surface
    /// anchored on every edge never gets) and the colour painted again unless a frame of that size
    /// is on screen; then the sizes lacking a frame are asked again.
    pub(crate) fn configured(&mut self, surface: &WlSurface, size: (u32, u32), shm: &Shm) -> Out {
        let Some(i) = self.backdrops.iter().position(|b| b.layer.wl_surface() == surface) else { return Out::Nothing };
        let b = &mut self.backdrops[i];
        if size.0 == 0 || size.1 == 0 || (b.logical == Some(size) && b.shown.is_some()) {
            return Out::Nothing;
        }
        b.logical = Some(size);
        self.paint_color(i, shm);
        self.refresh()
    }

    /// A backdrop's scale changed: the buffer size with it, so the colour again (a frame of the old
    /// size is gone; the next set for that size paints it), then the sizes asked again.
    pub(crate) fn scale_changed(&mut self, surface: &WlSurface, scale: i32, shm: &Shm) -> Out {
        let Some(i) = self.backdrops.iter().position(|b| b.layer.wl_surface() == surface) else { return Out::Nothing };
        let b = &mut self.backdrops[i];
        if b.scale == scale.max(1) {
            return Out::Nothing;
        }
        b.scale = scale.max(1);
        if b.logical.is_none() {
            return Out::Nothing;
        }
        self.paint_color(i, shm);
        self.refresh()
    }

    /// After a configure or a scale change: a set that waited for a backdrop starts, or the name
    /// shown is asked again for the sizes that lack it.
    pub(crate) fn refresh(&mut self) -> Out {
        let intent = if let Some(intent) = self.waiting.take() {
            intent
        } else {
            let last = self.last.clone();
            if !refresh_wanted(last.as_deref(), &self.views(), self.job.busy()) {
                return Out::Nothing;
            }
            // Without a name yet the refresh reads it when it starts, behind the set running.
            Intent { name: last.unwrap_or_default(), purpose: Purpose::Refresh }
        };
        self.job.ask(intent).into()
    }

    /// A mail of the decode thread, on the loop's thread: a frame is shown, an ending leads to the
    /// next thread to start.
    pub(crate) fn mail(&mut self, mail: WallpaperMail, shm: &Shm, exec: &dyn Executor) -> Out {
        match mail {
            WallpaperMail::Frame { generation, size, frame } => {
                self.frame(generation, size, frame.as_ref());
                Out::Nothing
            }
            WallpaperMail::Done { generation, outcome } => self.finish(generation, outcome, shm, exec),
        }
    }

    /// A frame of the decode thread of `generation`, for a buffer size: shown on the backdrops of
    /// that size, and the thread let go on.
    fn frame(&mut self, generation: u64, size: Size, frame: Option<&Frame>) {
        if !self.job.is_current(generation) {
            // Superseded: the thread ends at its next wait.
            self.gate = None;
            return;
        }
        let sizes: Vec<Option<Size>> = self.backdrops.iter().map(Backdrop::buffer_size).collect();
        let name = self.painting.clone();
        let targets = backdrops_for(&sizes, size);
        // One pool for the size, shared by its backdrops; a size no output has shows nothing.
        if !targets.is_empty() {
            match frame {
                Some(frame) => targets.into_iter().for_each(|i| self.backdrops[i].show(frame, &name)),
                None => log("wallpaper: frame not painted"),
            }
        }
        // A frame for a size no output has any more is skipped, the thread goes on.
        if self.gate.as_ref().is_some_and(|g| g.try_send(()).is_err()) {
            self.gate = None;
        }
    }

    /// The thread of `generation` ended: what a current set leads to, and the next to start.
    fn finish(&mut self, generation: u64, outcome: Result<(), Refused>, shm: &Shm, exec: &dyn Executor) -> Out {
        self.gate = None;
        let (done, next) = self.job.ended(generation);
        let Some(intent) = done else { return next.into() };
        match outcome {
            Ok(()) => {
                if let Purpose::Set { .. } = intent.purpose {
                    self.last = Some(intent.name.clone());
                    log("wallpaper: applied");
                }
                let (save, run_then) = after(intent.purpose, true);
                self.succeeded(exec, &intent.name, save, run_then);
            }
            Err(Refused::Unreadable) => log("wallpaper: refused, unreadable"),
            Err(Refused::NotAFile) => log("wallpaper: refused, not a file"),
            Err(Refused::TooLarge) => log("wallpaper: refused, too large"),
            Err(Refused::NotAnImage) => log("wallpaper: refused, not an image"),
            Err(Refused::Unsupported) => log("wallpaper: refused, unsupported"),
        }
        for i in stranded(intent.purpose, outcome.is_ok(), self.last.as_deref(), &self.views()) {
            self.paint_color(i, shm);
        }
        let walked = match intent.purpose {
            Purpose::Set { .. } => self.step.ended(&intent.name, outcome.is_err(), &self.dir),
            Purpose::Refresh => None,
        };
        let (after_it, told) = match walked {
            Some(Walked::On(name)) => (Some(Intent { name: name.into(), purpose: intent.purpose }), None),
            walked => (repair(intent.purpose, outcome.is_ok(), self.last.as_deref()), walked.map(|w| w == Walked::Passed)),
        };
        // Idle: it starts now. Busy (`next` started): it queues behind it.
        let again = after_it.and_then(|intent| self.job.ask(intent));
        match told {
            Some(reached) => Out::Unreadable(reached, next.or(again)),
            None => next.or(again).into(),
        }
    }

    /// A set worked: the name saved when remembered, `then` started when there is one.
    fn succeeded(&self, exec: &dyn Executor, name: &str, save: bool, run_then: bool) {
        if !save && !run_then {
            return;
        }
        let then = if run_then { self.then.as_ref() } else { None };
        let path_dirs = if then.is_none() { Vec::new() } else { ScanEnv::from_env(|k| std::env::var_os(k)).path_dirs };
        let ctx = RunContext { exec, spawner: spawner(&paths::runtime_dir()), path_dirs: &path_dirs };
        let file = self.dir.join(name);
        let outcome = apply_outcome(&ctx, &paths::state_dir(), name, &file, then, save);
        if outcome.saved == Some(false) {
            log("wallpaper: not saved");
        }
        if outcome.then == Some(false) {
            log("wallpaper: then could not start");
        }
    }

    /// The feature goes off: every backdrop (its surface with it) and what waited for one, the
    /// running decode ended at its next wait. The remembered name stays on disk.
    pub(crate) fn drop_all(&mut self) {
        self.on = false;
        self.backdrops.clear();
        self.last = None;
        self.waiting = None;
        self.gate = None;
    }
}

/// What followed a set that worked: whether the name was saved (None: not asked) and whether
/// `then` started (None: no `then`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Outcome {
    pub saved: Option<bool>,
    pub then: Option<bool>,
}

/// What a backdrop shows, for the job's scheduling: its buffer size and the frame on screen.
fn view_of(size: Option<Size>, shown: &Option<(Size, Box<str>)>) -> View<'_> {
    View { size, shown: shown.as_ref().map(|(size, name)| (*size, &**name)) }
}

/// Whether outputs get a backdrop: only with the feature on, so that off costs nothing.
pub(crate) fn wants_backdrops(on: bool) -> bool {
    on
}

/// After a set that worked: the name saved under `state_dir` when `save`, then `then` (None: none)
/// filled with `file` and started in its scope (`run::launch`, fire and forget).
pub(crate) fn apply_outcome(ctx: &RunContext, state_dir: &Path, name: &str, file: &Path, then: Option<&Argv>, save: bool) -> Outcome {
    let saved = save.then(|| save_wallpaper(state_dir, name).is_ok());
    let then = then.map(|then| fill(then, file).is_ok_and(|line| run::launch(ctx, &line).is_ok()));
    Outcome { saved, then }
}

/// The indexes of the backdrops whose configured buffer size is `size` (None: not configured yet).
fn backdrops_for(sizes: &[Option<Size>], size: Size) -> Vec<usize> {
    sizes.iter().enumerate().filter(|(_, s)| **s == Some(size)).map(|(i, _)| i).collect()
}

impl App {
    /// Runs a hook the compositor's events or the mail reach; a panic is logged by the launcher's
    /// guard (never its message) and the bar goes on.
    fn wallpaper_guarded<R>(&mut self, what: &str, f: impl FnOnce(&mut App) -> R) -> Option<R> {
        crate::shell::guard::guarded(what, || f(self))
    }

    /// Applies `name` of `w`'s folder: asked of the decode thread, which paints it on every
    /// backdrop; on success the name is saved and `then` started when `run_then`. A name that does
    /// not decode leaves the wallpaper as it was. Backdrops missing for the outputs known are made.
    pub(crate) fn wallpaper_apply(&mut self, w: &WallpaperConfig, name: &str, run_then: bool) {
        let Some(dir) = resolve_dir(&w.dir, home().as_deref()) else {
            log("wallpaper: could not start");
            return;
        };
        if !startable_name(name) {
            log("wallpaper: refused, unsupported");
            return;
        }
        self.wallpaper.step = Step::default();
        self.wallpaper.dir = dir;
        self.wallpaper.then = w.then.clone();
        self.wallpaper.on = true;
        let color = parse_color(&w.color).unwrap_or(0);
        let recolored = color != self.wallpaper.color;
        self.wallpaper.color = color;
        let qh = self.qh.clone();
        let known: Vec<WlOutput> = self.outputs.outputs().collect();
        for output in known {
            self.wallpaper_output_added(&qh, &output);
        }
        if recolored {
            for i in 0..self.wallpaper.backdrops.len() {
                if self.wallpaper.backdrops[i].logical.is_some() {
                    self.wallpaper.paint_color(i, &self.shm);
                }
            }
        }
        let intent = Intent { name: name.into(), purpose: Purpose::Set { run_then, remember: w.remember } };
        if self.wallpaper.backdrops.iter().all(|b| b.logical.is_none()) {
            // Nothing to paint on yet: the first configure starts it.
            self.wallpaper.waiting = Some(intent);
            return;
        }
        self.wallpaper.waiting = None;
        let started = self.wallpaper.job.ask(intent);
        self.wallpaper_run(started);
    }

    /// At start, once the loop exists: the remembered wallpaper applied again, `then` not run.
    pub(crate) fn wallpaper_at_start(&mut self, w: &WallpaperConfig, qh: &QueueHandle<App>) {
        let start = start_choice(w, &paths::state_dir(), home().as_deref());
        self.wallpaper_begin(w, qh, start);
    }

    /// `[wallpaper] dir` was set, changed or unset from the control center (`launcher.toml` with the
    /// saved values over it, read as an open reads it): the backdrops are created, or freed, and
    /// the remembered name is looked up in the new folder; none there shows the colour.
    pub(crate) fn wallpaper_dir_changed(&mut self) {
        self.wallpaper_guarded("dir changed", |app| app.dir_changed());
    }

    fn dir_changed(&mut self) {
        let (config, ..) = LauncherConfig::load_over(&config_path(&paths::config_dir()), &self.settings.saved.launcher);
        let w = config.wallpaper;
        match dir_change(&w, &paths::state_dir(), home().as_deref()) {
            DirChange::Drop => self.wallpaper.drop_all(),
            DirChange::Show(start) => {
                // What the old folder showed is not this one's: forgotten, the colour under it.
                self.wallpaper.last = None;
                self.wallpaper.waiting = None;
                self.wallpaper.gate = None;
                let qh = self.qh.clone();
                let nothing = start == Start::Nothing;
                self.wallpaper_begin(&w, &qh, start);
                if nothing {
                    for i in 0..self.wallpaper.backdrops.len() {
                        if self.wallpaper.backdrops[i].logical.is_some() {
                            self.wallpaper.paint_color(i, &self.shm);
                        }
                    }
                }
            }
        }
    }

    fn wallpaper_begin(&mut self, w: &WallpaperConfig, qh: &QueueHandle<App>, start: Start) {
        self.wallpaper.on = w.enabled();
        self.wallpaper.color = parse_color(&w.color).unwrap_or(0);
        // Outputs already announced got no `new_output` after this: their backdrops now.
        let known: Vec<WlOutput> = self.outputs.outputs().collect();
        for output in known {
            self.wallpaper_output_added(qh, &output);
        }
        match start {
            Start::Apply(choice) => self.wallpaper_apply(w, &choice.name, choice.run_then),
            Start::Unlisted => log("wallpaper: remembered name not listed"),
            Start::Nothing => {}
        }
    }

    /// `alpheus-launch --wallpaper next` (`shell/socket/glue/mod.rs`): `launcher.toml` read again (as
    /// an open does), the folder listed once, the image after the last one applied (remembered, or
    /// in memory with `remember = false`) applied. Done once the intent was asked (a decode that
    /// fails is logged, as a pick's is); an error in fixed words when the feature is off or the
    /// folder holds no image.
    pub(crate) fn wallpaper_verb(&mut self, request: &Request) -> Reply {
        self.wallpaper_guarded("verb", |app| app.wallpaper_next(request)).unwrap_or_else(|| Reply::Error("wallpaper failed".into()))
    }

    fn wallpaper_next(&mut self, request: &Request) -> Reply {
        let Request::Wallpaper(_) = request else { return Reply::Done };
        let (config, ..) = LauncherConfig::load_over(&config_path(&paths::config_dir()), &self.settings.saved.launcher);
        let w = config.wallpaper;
        match next_choice(&w, &paths::state_dir(), home().as_deref(), self.wallpaper.last.as_deref()) {
            Ok(choice) => {
                self.wallpaper_apply(&w, &choice.name, choice.run_then);
                self.wallpaper.step = Step::of(&choice.name);
                Reply::Done
            }
            Err(why) => {
                log("wallpaper: next refused");
                Reply::Error(why.into())
            }
        }
    }

    /// Starts what the scheduler handed back, and what each start that ends at once hands back.
    pub(crate) fn wallpaper_run(&mut self, mut next: Option<(u64, Intent)>) {
        while let Some((generation, intent)) = next.take() {
            // A panic in the start is caught: the job ends that generation, or it would stay
            // running for good and every later set would queue behind it.
            next = match self.wallpaper_guarded("spawn", |app| app.wallpaper_spawn(generation, intent)) {
                Some(next) => next,
                None => self.wallpaper.job.ended(generation).1,
            };
        }
    }

    /// The thread of `generation` for `intent`, the sizes asked being those the outputs lack now.
    /// A start that ends at once (nothing to paint, no thread) returns the next one to start.
    fn wallpaper_spawn(&mut self, generation: u64, intent: Intent) -> Option<(u64, Intent)> {
        // A refresh queued behind a set shows what that set chose: the name is read at the start.
        let name = match intent.purpose {
            Purpose::Set { .. } => intent.name.clone(),
            Purpose::Refresh => match self.wallpaper.last.clone() {
                Some(name) => name,
                None => return self.wallpaper.job.ended(generation).1,
            },
        };
        let sizes = sizes_to_paint(intent.purpose, &self.wallpaper.views(), &name);
        if sizes.is_empty() {
            if self.wallpaper.backdrops.iter().all(|b| b.logical.is_none()) {
                // The outputs went meanwhile: a set waits for the next configure.
                if matches!(intent.purpose, Purpose::Set { .. }) {
                    self.wallpaper.waiting = Some(intent);
                }
                return self.wallpaper.job.ended(generation).1;
            }
            // Every output already shows it: nothing to paint, the set still ends well.
            let out = self.wallpaper.finish(generation, Ok(()), &self.shm, self.exec.as_ref());
            self.map_wallpaper(out);
            return None;
        }
        let Some(tx) = self.mail.clone() else { return self.wallpaper.job.ended(generation).1 };
        let path = self.wallpaper.dir.join(&*name);
        let color = self.wallpaper.color;
        let (gate_tx, gate_rx) = sync_channel(1);
        // The thread makes the pools: it holds the bound `wl_shm` (a proxy, cloneable and `Send`).
        let shm = SimpleGlobal::<WlShm, 1>::from_bound(self.shm.wl_shm().clone());
        let started = std::thread::Builder::new().name("alpheus-wallpaper".into()).spawn(move || {
            let send = |m| Sender::send(&tx, Mail::Wallpaper(m)).is_ok();
            let make = |size, fill: &dyn Fn(&mut [u8])| Frame::new(&shm, size, fill).ok();
            run_thread(&send, &make, generation, &gate_rx, |deliver| decode(&path, &sizes, color, deliver));
        });
        if started.is_err() {
            log("wallpaper: could not start");
            return self.wallpaper.job.ended(generation).1;
        }
        self.wallpaper.gate = Some(gate_tx);
        self.wallpaper.painting = name;
        None
    }
}

impl App {
    pub(crate) fn wallpaper_output_added(&mut self, qh: &QueueHandle<App>, output: &WlOutput) {
        self.wallpaper_guarded("output added", |app| app.output_added(qh, output));
    }

    /// An output appeared: its backdrop, painted with the colour once the compositor configures it.
    fn output_added(&mut self, qh: &QueueHandle<App>, output: &WlOutput) {
        if !wants_backdrops(self.wallpaper.on) || self.wallpaper.backdrops.iter().any(|b| b.output == *output) {
            return;
        }
        let scale = self.outputs.info(output).map_or(1, |i| i.scale_factor);
        self.wallpaper.backdrops.push(Backdrop::new(&self.compositor, &self.layers, self.viewporter.as_ref(), output, scale, qh));
    }
}

#[cfg(test)]
mod tests;
