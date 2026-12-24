//! The displays' wiring on the daemon's state: the output manager bound by `wlr/mod.rs`, its events turned
//! into the controller's, the controller's actions run, and the replies to the socket's displays verbs.
//!
//! Never: send a configuration the controller did not ask for, or write to the compositor in any other
//! way (power management included); write a screen's identity or an error text that may quote one into
//! a log line (a profile's name is the user's own word); start a thread or a command, or read anything
//! unbounded.
//! See: docs/features/displays.md, docs/decisions.md ("The displays are changed by the daemon, and its
//! trial lives there")

use crate::features::displays::wlr::Wlr;
use crate::shell::guard::guarded;
use crate::shell::socket::pending::Pending;
use crate::wayland::App;
use alpheus_base::log::write as log;
use alpheus_common::displays::profiles::{self, Profile};
use alpheus_common::displays::wire::status::Status;
use alpheus_common::displays::wire::{ERROR_NO_MANAGER, ERROR_NO_TRIAL, ERROR_OFF, Snapshot, decode_desired, encode_snapshot};
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::paths;
use alpheus_common::theme::settings::MAX_FILE;
use alpheus_config::panels::displays_config::DisplaysConfig;
use alpheus_displays::control::action::Action;
use alpheus_displays::control::controller::Controller;
use alpheus_displays::control::event::Event;
use alpheus_displays::control::reply_to::ReplyTo;
use alpheus_displays::model::head::{Head, to_output};
use alpheus_displays::model::target::Target;
use alpheus_surface::deadline::DeadlineTimer;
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

/// What the root does with an answer: tell the hooks the profiles the compositor accepted.
#[must_use]
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Out {
    Nothing,
    Applied(Vec<String>),
}

/// The output manager, its controller and their timer; on the app only with `displays` in
/// `modules` and a compositor that has the manager.
pub(crate) struct OutputsApp {
    controller: Controller,
    pub(crate) wlr: Wlr,
    /// The controller's next deadline, armed only while there is one.
    wake: DeadlineTimer,
    drm_dir: PathBuf,
    /// displays.toml, read only when the debounce ends with `auto` on.
    profiles_path: PathBuf,
    links: DisplayLinks,
    invalid: InvalidFile,
    /// The TUI's try waiting for the compositor's answer.
    client: TryClient,
    /// The profiles the compositor accepted, waiting for `applied` to hand them to the hooks.
    applied: Vec<String>,
}

/// The client of the try in flight, and the watch on its hang-up (edge-triggered, as the
/// dmenu client's: a client that half-closed would stay readable). At most one. The watch exists
/// only while the client waits for the compositor's answer (the watchdog's 5 s at most).
#[derive(Default)]
pub(crate) struct TryClient {
    pending: Option<Pending>,
    watch: Option<(LoopHandle<'static, App>, RegistrationToken)>,
}

/// The fingerprint of the invalid displays.toml last logged: one line per change of the file.
#[derive(Debug, Default)]
pub(crate) struct InvalidFile {
    last: Option<u64>,
}

/// The DisplayLink flag of each head, read once per new head name (`is_displaylink` is
/// injected for the tests).
#[derive(Debug, Default)]
pub(crate) struct DisplayLinks {
    /// The heads of the last `done`, with their flag.
    known: Vec<(String, bool)>,
}

/// The profiles accepted so far, handed over once.
pub(super) fn taken(applied: &mut Vec<String>) -> Out {
    match applied.is_empty() {
        true => Out::Nothing,
        false => Out::Applied(std::mem::take(applied)),
    }
}

impl OutputsApp {
    /// Binds the manager; None when the compositor has none.
    pub(crate) fn bind(globals: &GlobalList, qh: &QueueHandle<App>, config: &DisplaysConfig) -> Option<OutputsApp> {
        Some(OutputsApp {
            controller: Controller::new(config.auto),
            wlr: Wlr::bind(globals, qh)?,
            wake: DeadlineTimer::new(),
            drm_dir: config.drm_dir.clone(),
            profiles_path: paths::config_dir().join("displays.toml"),
            links: DisplayLinks::default(),
            invalid: InvalidFile::default(),
            client: TryClient::default(),
            applied: Vec::new(),
        })
    }

    /// `[displays] auto` changed (the control center): judged at the next hotplug.
    pub(crate) fn set_auto(&mut self, auto: bool) {
        self.controller.set_auto(auto);
    }

    /// A manager `done`: the heads, their DisplayLink flag set, to the controller.
    pub(crate) fn done(&mut self, mut heads: Vec<Head>, qh: &QueueHandle<App>, now: Instant) -> Out {
        let (links, drm_dir) = (&mut self.links, &self.drm_dir);
        links.mark(&mut heads, |name| is_displaylink(drm_dir, name));
        self.event(Event::Done(heads), qh, now)
    }

    /// One event to the controller, its actions run; the profiles the compositor accepted since the
    /// last answer come back for the hooks.
    pub(crate) fn event(&mut self, e: Event, qh: &QueueHandle<App>, now: Instant) -> Out {
        let actions = self.controller.on_event(e, now);
        self.run(actions, qh, now);
        self.applied()
    }

    /// The controller's deadline passed (the timer's source is dropped): displays.toml is read now.
    pub(crate) fn tick(&mut self, qh: &QueueHandle<App>, now: Instant) -> Out {
        self.wake.fired();
        let path = self.profiles_path.clone();
        let read = Cell::new(None);
        let actions = self.controller.tick(
            &|| {
                let (profiles, invalid) = read_profiles(&path);
                read.set(Some(invalid));
                profiles
            },
            now,
        );
        if let Some(invalid) = read.get()
            && self.invalid.note(invalid)
        {
            log(LOG_INVALID_FILE);
        }
        self.run(actions, qh, now);
        self.applied()
    }

    /// The try's client hung up, or answered: true once nobody waits.
    pub(crate) fn client_check(&mut self) -> bool {
        self.client.check()
    }

    /// The try's client waits for the compositor, watched for a hang-up.
    pub(crate) fn wait(&mut self, pending: Pending, handle: Option<&LoopHandle<'static, App>>) {
        self.client.wait(pending, handle);
    }

    /// A displays verb from the launcher socket: answered at once, or the connection kept (a try whose
    /// client waits for the compositor); what the controller applied comes back for the root.
    /// With no controller (`displays` is None) the client hears why; `wait` keeps the connection of a
    /// try whose client waits for the compositor.
    pub(crate) fn answer(
        displays: Option<&mut OutputsApp>,
        request: &Request,
        conn: crate::shell::socket::pending::conn::Conn,
        qh: &QueueHandle<App>,
        wait: impl FnOnce(&mut OutputsApp, Pending),
        module_on: bool,
    ) -> Out {
        let Some(d) = displays else {
            crate::shell::socket::glue::reply_guarded(conn, &unavailable(module_on));
            return Out::Nothing;
        };
        let reply = verb_guarded(|| d.verb(request, qh));
        let out = d.applied();
        match reply {
            Some(reply) => crate::shell::socket::glue::reply_guarded(conn, &reply),
            None => wait(d, conn.into_pending()),
        }
        out
    }

    /// The timer on the controller's next deadline; none at rest.
    pub(crate) fn sync<D: 'static>(&mut self, handle: Option<&LoopHandle<'static, D>>, tick: fn(&mut D, Instant)) {
        self.wake.sync_opt(handle, self.controller.next_deadline(), tick);
    }

    /// The daemon stops: a trial, open or flying, gets its state from before sent back (the
    /// shutdown's flush carries it; no answer is waited for).
    pub(crate) fn shutdown(&mut self, qh: &QueueHandle<App>, now: Instant) {
        let actions = self.controller.shutdown(now);
        self.run(actions, qh, now);
    }

    /// The compositor stopped the manager: the waiting client is told, the manager dropped, the
    /// timer removed.
    pub(crate) fn gone<D: 'static>(mut self, handle: Option<&LoopHandle<'static, D>>, tick: fn(&mut D, Instant)) {
        self.client.answer(Reply::Error(ERROR_NO_MANAGER.into()));
        self.wlr.abandon(None);
        self.wake.sync_opt(handle, None, tick);
    }

    /// The profiles the compositor accepted since the last call.
    fn applied(&mut self) -> Out {
        taken(&mut self.applied)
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
pub(super) fn verb_guarded(f: impl FnOnce() -> Option<Reply>) -> Option<Reply> {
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
pub(super) fn try_reply(answer: Result<(), &'static str>) -> Reply {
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

impl TryClient {
    #[cfg(test)]
    pub(super) fn waiting(&self) -> bool {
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
                Ok(if app.displays.as_mut().is_none_or(|d| d.client_check()) { PostAction::Remove } else { PostAction::Continue })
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

/// displays.toml's profiles, and a fingerprint of the file when it is invalid or unreadable
/// (None when absent or valid). At most `MAX_FILE` bytes of a regular file are read; the open
/// never blocks (a FIFO is opened non-blocking, then refused).
pub(crate) fn read_profiles(path: &Path) -> (Vec<Profile>, Option<u64>) {
    read_profiles_with(path, &mut alpheus_paint::memory::release_memory)
}

/// `read_profiles`; `release` runs after a parse of more than `RELEASE_AFTER` bytes.
pub(super) fn read_profiles_with(path: &Path, release: &mut dyn FnMut()) -> (Vec<Profile>, Option<u64>) {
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
