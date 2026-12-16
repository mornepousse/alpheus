//! The displays' wiring on the daemon's state: the output manager bound by `wlr.rs`, its events turned
//! into the controller's, the controller's actions run, and the replies to the socket's displays
//! verbs.
//!
//! This is the glue between three things. `wlr.rs` speaks the compositor's output protocol; `control.rs`
//! is the pure controller (one configuration in flight, the hotplug debounce, the automatic profiles,
//! the DisplayLink 120 Hz rule and the 15 s trial); `model.rs` is the model of the heads. This file hands
//! the controller what happens (a `done`, a verb, the timer firing) and carries out what it answers: it
//! sends a configuration, writes a log line, answers the waiting client, tells the hooks which profile
//! was applied. It is the only file that calls `wlr.send` (a guardrail,
//! `the_daemon_only_reads_from_the_compositor`, checks that); `wlr.rs` builds and applies the
//! configuration. So every change goes through the controller's rules.
//!
//! One `DeadlineTimer` follows `Controller::next_deadline`: the debounce, the watchdog, the trial, or the
//! retry of a profile the 3-a-minute limit skipped; none at rest. DisplayLink heads are told from
//! `[displays] drm_dir`, read once per new head name, never watched, and nothing is opened under `/dev`.
//!
//! Never:
//! - send a configuration that the controller did not ask for, or write to the compositor in any other
//!   way (power management included);
//! - write a screen's identity or an error text that may quote one into a log line: only the fixed
//!   lines, and a profile's name, which is the user's own word (`profile_line`);
//! - start a thread or a command (the module is checked by `the_tray_spawns_no_thread`), or read
//!   anything unbounded: `displays.toml` is read capped, from a regular file only.
//!
//! See: docs/features/displays.md, and docs/decisions.md ("The displays are changed by the daemon, and its
//! trial lives there", "displays.toml is read at each evaluation of the profiles, never watched", "A DisplayLink
//! screen is told from the DRM directory, once per screen name").

use crate::config::{DisplaysConfig, ModuleId};
use crate::deadline::DeadlineTimer;
use crate::features::displays::control::{Action, Controller, Event, ReplyTo};
use crate::features::displays::model::{Head, Target, to_output};
use crate::features::displays::wlr::Wlr;
use crate::features::launcher::host::guarded;
use crate::features::launcher::socket::{Conn, Pending};
use crate::features::launcher::socket_glue::reply_guarded;
use crate::log::write as log;
use crate::wayland::App;
use alpheus_common::displays::profiles::{self, Profile};
use alpheus_common::displays::wire::{ERROR_NO_MANAGER, ERROR_NO_TRIAL, ERROR_OFF, Snapshot, Status, decode_desired, encode_snapshot};
use alpheus_common::launcher_ipc::{Reply, Request};
use alpheus_common::paths;
use alpheus_common::theme::settings::MAX_FILE;
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::{Interest, LoopHandle, Mode, PostAction, RegistrationToken};
use smithay_client_toolkit::reexports::client::QueueHandle;
use smithay_client_toolkit::reexports::client::globals::GlobalList;
use std::cell::Cell;
use std::collections::VecDeque;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Entries of `drm_dir` looked at, at most (a machine has a handful).
const MAX_DRM_ENTRIES: usize = 512;
/// The line for an invalid or unreadable displays.toml: never its error, which may quote a
/// screen's identity.
const LOG_INVALID_FILE: &str = "displays: displays.toml invalid";
/// Characters of a profile name in its log line.
const MAX_LOGGED_NAME: usize = 64;
/// A displays.toml parsed past this many bytes hands its parse's peak back to the system.
const RELEASE_AFTER: usize = 8 * 1024;

/// The output manager, its controller and their timer; on the app only with `displays` in
/// `modules` and a compositor that has the manager.
pub(crate) struct OutputsApp {
    controller: Controller,
    pub(crate) wlr: Wlr,
    /// The controller's next deadline, armed only while there is one.
    timer: DeadlineTimer,
    drm_dir: PathBuf,
    /// displays.toml, read only when the debounce ends with `auto` on.
    profiles_path: PathBuf,
    links: DisplayLinks,
    invalid: InvalidFile,
    /// The TUI's try waiting for the compositor's answer.
    client: TryClient,
    /// The profiles the compositor accepted, waiting for `displays_applied` to hand them to the hooks.
    applied: Vec<String>,
}

impl OutputsApp {
    /// Binds the manager; None when the compositor has none.
    pub(crate) fn bind(globals: &GlobalList, qh: &QueueHandle<App>, config: &DisplaysConfig) -> Option<OutputsApp> {
        Some(OutputsApp {
            controller: Controller::new(config.auto),
            wlr: Wlr::bind(globals, qh)?,
            timer: DeadlineTimer::new(),
            drm_dir: config.drm_dir.clone(),
            profiles_path: paths::config_dir().join("displays.toml"),
            links: DisplayLinks::default(),
            invalid: InvalidFile::default(),
            client: TryClient::default(),
            applied: Vec::new(),
        })
    }

    /// Runs the controller's actions; a configuration that cannot be built is answered as
    /// invalid, at once.
    fn run(&mut self, actions: Vec<Action>, qh: &QueueHandle<App>, now: Instant) {
        let OutputsApp { controller, wlr, client, applied, .. } = self;
        if let Some(answer) = execute(controller, actions, now, &mut |g, t| wlr.send(g, t, qh).is_ok(), applied) {
            client.answer(try_reply(answer));
        }
        // A configuration the controller gave up on (the watchdog) is destroyed.
        self.wlr.abandon(self.controller.in_flight());
    }

    /// One displays verb: its reply now, or None for a try whose client is kept until the
    /// compositor answers.
    fn verb(&mut self, request: &Request, qh: &QueueHandle<App>) -> Option<Reply> {
        let now = Instant::now();
        let OutputsApp { controller, wlr, applied, .. } = self;
        let reply = verb(controller, request, now, &mut |g, t| wlr.send(g, t, qh).is_ok(), applied);
        self.wlr.abandon(self.controller.in_flight());
        reply
    }
}

/// A displays verb behind the error boundary of the other verbs: a panic (a hostile body, a
/// bug) answers `internal error` and never takes the bar down.
fn verb_guarded(f: impl FnOnce() -> Option<Reply>) -> Option<Reply> {
    // `guarded` gives None when `f` panicked; otherwise the verb's own reply, which is itself an
    // `Option` (None: a try whose client waits), hence the double layer.
    match guarded("displays verb", f) {
        Some(reply) => reply,
        None => Some(Reply::Error("internal error".into())),
    }
}

/// Runs the controller's actions; `send` builds and sends one configuration (false: it could
/// not be built, answered as invalid at once). Returns the try's answer when one came; the
/// profiles the compositor accepted are pushed on `applied`.
pub(crate) fn execute(
    controller: &mut Controller,
    actions: Vec<Action>,
    now: Instant,
    send: &mut dyn FnMut(u64, &[Target]) -> bool,
    applied: &mut Vec<String>,
) -> Option<Result<(), &'static str>> {
    let mut answer = None;
    let mut queue: VecDeque<Action> = actions.into();
    while let Some(action) = queue.pop_front() {
        match action {
            Action::Send(generation, targets) => {
                if !send(generation, &targets) {
                    queue.extend(controller.on_event(Event::Invalid(generation), now));
                }
            }
            Action::Log(line) => log(line),
            Action::LogProfile(name) => log(&profile_line(&name)),
            Action::Reply(ReplyTo::Try, a) => answer = Some(a),
            Action::ProfileApplied(name) => applied.push(name),
        }
    }
    answer
}

/// A try's answer on the socket.
fn try_reply(answer: Result<(), &'static str>) -> Reply {
    match answer {
        Ok(()) => Reply::Done,
        Err(e) => Reply::Error(e.into()),
    }
}

/// The snapshot the `outputs` verb sends: the heads of the last `done` and the trial (an end
/// is reported once).
pub(crate) fn snapshot(controller: &mut Controller, now: Instant) -> Snapshot {
    Snapshot { status: Status::Ready, outputs: controller.heads().iter().map(to_output).collect(), trial: controller.trial_state(now) }
}

/// A displays verb against the controller: its reply, or None for a try whose answer comes
/// from the compositor (at most the watchdog later). `send` as in `execute`.
pub(crate) fn verb(
    controller: &mut Controller,
    request: &Request,
    now: Instant,
    send: &mut dyn FnMut(u64, &[Target]) -> bool,
    applied: &mut Vec<String>,
) -> Option<Reply> {
    let actions = match request {
        Request::Outputs => return Some(Reply::Outputs(encode_snapshot(&snapshot(controller, now)))),
        Request::OutputsTry(body) => {
            let steps = match decode_desired(body) {
                Ok(steps) => steps,
                Err(e) => return Some(Reply::Error(format!("malformed request: {e}"))),
            };
            match controller.try_(&steps, now) {
                Ok(actions) => return execute(controller, actions, now, send, applied).map(try_reply),
                Err(e) => return Some(Reply::Error(e.into())),
            }
        }
        // Since the daemon started, no try: a trial it held before is lost (never "done").
        Request::OutputsKeep | Request::OutputsRevert if !controller.trial_seen() => return Some(Reply::Error(ERROR_NO_TRIAL.into())),
        Request::OutputsKeep => controller.keep(now),
        Request::OutputsRevert => controller.revert(now),
        _ => return Some(Reply::Error("not a displays verb".into())),
    };
    // Keep and revert answer no try; what they send is answered by the compositor later.
    execute(controller, actions, now, send, applied);
    Some(Reply::Done)
}

/// The answer to a displays verb when there is no controller: the module is off, or the
/// compositor has no output manager.
pub(crate) fn unavailable(module_on: bool) -> Reply {
    let why = if module_on { ERROR_NO_MANAGER } else { ERROR_OFF };
    Reply::Error(why.into())
}

/// The client of the try in flight, and the watch on its hang-up (edge-triggered, as the
/// dmenu client's: a client that half-closed would stay readable). At most one. The watch exists
/// only while the client waits for the compositor's answer (the watchdog's 5 s at most).
#[derive(Default)]
pub(crate) struct TryClient {
    pending: Option<Pending>,
    watch: Option<(LoopHandle<'static, App>, RegistrationToken)>,
}

impl TryClient {
    #[cfg(test)]
    fn waiting(&self) -> bool {
        self.pending.is_some()
    }

    /// Keeps `pending` until the answer; watched for a hang-up when there is a loop. A watch
    /// that cannot be made is not logged (only the fixed lines are): a client gone is then
    /// noticed at its answer, the watchdog's at the latest.
    pub(crate) fn wait(&mut self, pending: Pending, handle: Option<&LoopHandle<'static, App>>) {
        // One try at a time: the controller refuses a second, and this one is told so
        // rather than dropped without a word.
        self.answer(Reply::Error("another change is in progress".into()));
        self.unwatch();
        if let Some(handle) = handle
            && let Ok(fd) = pending.fd().try_clone_to_owned()
        {
            let source = Generic::new(fd, Interest::READ, Mode::Edge);
            let watch = handle.insert_source(source, |_, _, app: &mut App| {
                Ok(if app.displays_client_check() { PostAction::Remove } else { PostAction::Continue })
            });
            self.watch = watch.ok().map(|token| (handle.clone(), token));
        }
        self.pending = Some(pending);
    }

    /// The answer to the waiting client, if one still waits; true when it was sent.
    pub(crate) fn answer(&mut self, reply: Reply) -> bool {
        self.unwatch();
        match self.pending.take() {
            Some(p) => {
                p.reply(&reply);
                true
            }
            None => false,
        }
    }

    /// The client hung up: it is dropped (its answer, when it comes, goes nowhere). True when
    /// nobody waits any more.
    pub(crate) fn check(&mut self) -> bool {
        if let Some(pending) = &self.pending
            && pending.hung_up()
        {
            self.pending = None;
        }
        if self.pending.is_none() {
            // The watch's own source returns Remove: forget its token, never remove it twice.
            self.watch = None;
            return true;
        }
        false
    }

    fn unwatch(&mut self) {
        if let Some((handle, token)) = self.watch.take() {
            handle.remove(token);
        }
    }
}

/// `displays: profile "<name>" does not resolve`, the name (the user's own words) on one line.
fn profile_line(name: &str) -> String {
    let name: String = name.chars().take(MAX_LOGGED_NAME).map(|c| if c.is_control() { ' ' } else { c }).collect();
    format!("displays: profile \"{name}\" does not resolve")
}

impl App {
    /// A manager `done`: the heads, their DisplayLink flag set, to the controller.
    pub(crate) fn displays_done(&mut self, mut heads: Vec<Head>) {
        let Some(d) = self.displays.as_mut() else { return };
        let (links, drm_dir) = (&mut d.links, &d.drm_dir);
        links.mark(&mut heads, |name| is_displaylink(drm_dir, name));
        self.displays_event(Event::Done(heads));
        self.displays_applied();
    }

    /// The profiles the compositor accepted since the last call go to the hooks.
    fn displays_applied(&mut self) {
        let Some(d) = self.displays.as_mut() else { return };
        for name in std::mem::take(&mut d.applied) {
            self.hooks_displays(&name);
        }
    }

    /// One event to the controller, its actions run, the timer following.
    pub(crate) fn displays_event(&mut self, e: Event) {
        let now = Instant::now();
        let Some(d) = self.displays.as_mut() else { return };
        let actions = d.controller.on_event(e, now);
        d.run(actions, &self.qh, now);
        self.displays_sync();
        self.displays_applied();
    }

    /// The controller's deadline passed (the timer's source is dropped).
    fn displays_tick(app: &mut App, now: Instant) {
        let Some(d) = app.displays.as_mut() else { return };
        d.timer.fired();
        let path = d.profiles_path.clone();
        let read = Cell::new(None);
        let actions = d.controller.tick(
            &|| {
                let (profiles, invalid) = read_profiles(&path);
                read.set(Some(invalid));
                profiles
            },
            now,
        );
        if let Some(invalid) = read.get()
            && d.invalid.note(invalid)
        {
            log(LOG_INVALID_FILE);
        }
        d.run(actions, &app.qh, now);
        app.displays_sync();
        app.displays_applied();
    }

    /// The timer on the controller's next deadline; none at rest.
    pub(crate) fn displays_sync(&mut self) {
        if let Some(d) = self.displays.as_mut() {
            let next = d.controller.next_deadline();
            d.timer.sync_opt(self.loop_handle.as_ref(), next, App::displays_tick);
        }
    }

    /// A displays verb from the launcher socket (`features/launcher/socket_glue.rs`).
    pub(crate) fn displays_verb(&mut self, request: &Request, conn: Conn) {
        let module_on = self.bar.config.modules.contains(&ModuleId::Displays);
        let (qh, handle) = (self.qh.clone(), self.loop_handle.clone());
        let reply = match self.displays.as_mut() {
            Some(d) => verb_guarded(|| d.verb(request, &qh)),
            None => Some(unavailable(module_on)),
        };
        match (reply, self.displays.as_mut()) {
            (Some(reply), _) => reply_guarded(conn, &reply),
            (None, Some(d)) => d.client.wait(conn.into_pending(), handle.as_ref()),
            (None, None) => reply_guarded(conn, &unavailable(module_on)),
        }
        self.displays_sync();
        self.displays_applied();
    }

    /// The try's client watch fired: true once nobody waits (the watch is removed). `is_none_or` is
    /// true when there are no displays at all, so a watch left behind removes itself.
    fn displays_client_check(&mut self) -> bool {
        self.displays.as_mut().is_none_or(|d| d.client.check())
    }

    /// The daemon stops: a trial, open or flying, gets its state from before sent back (the
    /// shutdown's flush carries it; no answer is waited for).
    pub(crate) fn displays_shutdown(&mut self) {
        let now = Instant::now();
        let Some(d) = self.displays.as_mut() else { return };
        let actions = d.controller.shutdown(now);
        d.run(actions, &self.qh, now);
    }

    /// The compositor stopped the manager: the timer goes, then everything else.
    pub(crate) fn displays_gone(&mut self) {
        if let Some(mut d) = self.displays.take() {
            d.client.answer(Reply::Error(ERROR_NO_MANAGER.into()));
            d.wlr.abandon(None);
            d.timer.sync_opt(self.loop_handle.as_ref(), None, App::displays_tick);
        }
    }
}

/// displays.toml's profiles, and a fingerprint of the file when it is invalid or unreadable
/// (None when absent or valid). At most `MAX_FILE` bytes of a regular file are read; the open
/// never blocks (a FIFO is opened non-blocking, then refused).
pub(crate) fn read_profiles(path: &Path) -> (Vec<Profile>, Option<u64>) {
    read_profiles_with(path, &mut crate::memory::release_memory)
}

/// `read_profiles`; `release` runs after a parse of more than `RELEASE_AFTER` bytes.
fn read_profiles_with(path: &Path, release: &mut dyn FnMut()) -> (Vec<Profile>, Option<u64>) {
    match read_regular(path) {
        Ok(text) => {
            let read = match profiles::parse(&text) {
                Ok(p) => (p, None),
                Err(_) => {
                    let mut h = DefaultHasher::new();
                    text.hash(&mut h);
                    (Vec::new(), Some(h.finish()))
                }
            };
            // The parse peaks at many times the file's size; glibc would keep that high-water.
            if text.len() > RELEASE_AFTER {
                drop(text);
                release();
            }
            read
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Vec::new(), None),
        Err(_) => (Vec::new(), Some(0)),
    }
}

fn read_regular(path: &Path) -> std::io::Result<String> {
    let file = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(path)?;
    if !file.metadata()?.is_file() {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "not a regular file"));
    }
    let mut text = String::new();
    file.take(MAX_FILE).read_to_string(&mut text)?;
    Ok(text)
}

/// The fingerprint of the invalid displays.toml last logged: one line per change of the file.
#[derive(Debug, Default)]
pub(crate) struct InvalidFile {
    last: Option<u64>,
}

impl InvalidFile {
    /// Notes the file's state (`read_profiles`' fingerprint); true when its line is due.
    pub(crate) fn note(&mut self, invalid: Option<u64>) -> bool {
        let due = invalid.is_some() && invalid != self.last;
        self.last = invalid;
        due
    }
}

/// Whether the connector `name` is on a DRM card driven by `evdi` (DisplayLink): the
/// `card<N>-<name>` entry of `drm_dir` whose card's driver link names `evdi`. On sysfs the
/// connector's `device` is its card, whose `device/driver` is the driver; a `device/driver`
/// right under the connector is accepted too. Links are read, never followed into files.
pub(crate) fn is_displaylink(drm_dir: &Path, name: &str) -> bool {
    let Ok(entries) = std::fs::read_dir(drm_dir) else { return false };
    // `flatten` skips the entries that could not be read.
    for entry in entries.flatten().take(MAX_DRM_ENTRIES) {
        let file_name = entry.file_name();
        let Some(entry_name) = file_name.to_str() else { continue };
        if connector_of(entry_name) != Some(name) {
            continue;
        }
        for link in ["device/device/driver", "device/driver"] {
            let Ok(target) = std::fs::read_link(entry.path().join(link)) else { continue };
            let Some(driver) = target.file_name() else { continue };
            if driver.to_string_lossy().ends_with("evdi") {
                return true;
            }
        }
    }
    false
}

/// The connector of a `card<N>-<connector>` entry.
fn connector_of(entry: &str) -> Option<&str> {
    let rest = entry.strip_prefix("card")?;
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    // The digits are ASCII, so `digits` is a character boundary and the slice cannot panic.
    let connector = rest[digits..].strip_prefix('-')?;
    if connector.is_empty() {
        return None;
    }
    Some(connector)
}

/// The DisplayLink flag of each head, read once per new head name (`is_displaylink` is
/// injected for the tests).
#[derive(Debug, Default)]
pub(crate) struct DisplayLinks {
    /// The heads of the last `done`, with their flag.
    known: Vec<(String, bool)>,
}

impl DisplayLinks {
    /// Sets `displaylink` on every head; only a name not in the last `done` is read.
    pub(crate) fn mark(&mut self, heads: &mut [Head], mut read: impl FnMut(&str) -> bool) {
        let mut known = Vec::with_capacity(heads.len());
        for h in heads.iter_mut() {
            h.displaylink = match self.known.iter().find(|(n, _)| *n == h.name) {
                Some(&(_, flag)) => flag,
                None => read(&h.name),
            };
            known.push((h.name.clone(), h.displaylink));
        }
        self.known = known;
    }
}

#[cfg(test)]
mod tests;
