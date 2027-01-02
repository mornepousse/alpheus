//! The launcher as one feature: its socket requests, bar button, catalog and windows.
//!
//! Socket requests are decided purely (`decide`); the bar button, the scan's catalog, the
//! compositor's windows and a dmenu client's hang-up follow. Every entry point is behind
//! `guarded`: a launcher error closes the launcher, never the bar.

pub(super) mod action;
mod decide;
pub(super) mod open;
pub(super) mod opened;
pub(super) mod scan_mail;
mod scan_rules;
pub(super) mod script_owner;
mod windows;

use crate::features::launcher::host::action::Action;
use crate::features::launcher::host::decide::{decide, opened};
use crate::features::launcher::host::open::{apps_open_model, load_history};
use crate::features::launcher::host::opened::Opened;
use crate::features::launcher::host::scan_mail::start_scan;
use crate::features::launcher::host::scan_rules::scan_refusal_is_an_error;
use crate::features::launcher::host::script_owner::ScriptOwner;
use crate::features::launcher::host::windows::{adopt_windows, feeds_windows, toplevels};
use crate::features::launcher::surface::closing::reply_on_close;
use crate::features::tools::clipboard_state;
use crate::shell::debounce::toggle_is_debounced;
use crate::shell::guard::guarded;
use crate::shell::overlay::CloseReason;
use crate::shell::socket::conn::Conn;
use crate::wayland::App;
use alpheus_base::log::write as log;
use alpheus_common::paths;
use alpheus_config::launcher::launcher_config::read_config;
use alpheus_config::launcher::snippets::read_snippets;
use alpheus_ipc::launcher_ipc::dmenu_flags::DmenuFlags;
use alpheus_ipc::launcher_ipc::reply::Reply;
use alpheus_ipc::launcher_ipc::request::Request;
use alpheus_launcher::state::launcher::Launcher;
use alpheus_launcher::state::outcome::Outcome;
use alpheus_launcher::state::queries;
use alpheus_launcher_kit::files::recent_plan::RecentPlan;
use alpheus_launcher_kit::scan::catalog::Catalog;
use alpheus_launcher_kit::scan::scan_env::ScanEnv;
use alpheus_launcher_kit::scan::source_plan::SourcePlan;
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::{Interest, Mode, PostAction};
use smithay_client_toolkit::reexports::client::QueueHandle;
use std::io;
use std::time::{Duration, Instant};

// What the tests of this folder reach through `super::*`.
#[cfg(test)]
use crate::features::launcher::host::decide::open_after;
#[cfg(test)]
use crate::features::launcher::host::scan_rules::{SCAN_STUCK_AFTER, catalog_is_current, entries_are_current, takes_scan_deliveries};
#[cfg(test)]
use crate::features::launcher::host::windows::windows_changed;
#[cfg(test)]
use crate::shell::debounce::TOGGLE_DEBOUNCE;
#[cfg(test)]
use alpheus_compositor::state::toplevel::Toplevel;
#[cfg(test)]
use alpheus_config::launcher::launcher_config::LauncherConfig;
#[cfg(test)]
use alpheus_launcher_kit::usage::history::History;

/// The message shown in the box when `spawn_scan` is refused (a previous
/// scan still stuck, e.g. a hung mount): the box stays open with the
/// windows and history it already has, only commands/apps are missing —
/// one log line (the caller), never closed, never retried in a loop.
pub(crate) fn scan_failure_message(e: &io::Error) -> String {
    format!("could not scan applications: {e}")
}

/// A scan that failed for good: an empty catalog and the message in its place.
pub(crate) fn scan_failed(model: &mut Launcher, e: &io::Error) {
    model.set_catalog(Catalog::default());
    model.set_recent(Vec::new());
    model.show_message(scan_failure_message(e));
}

impl App {
    /// Runs a launcher entry point; a panic closes the launcher (Error reply to a waiting client), the bar goes on.
    pub(crate) fn launcher_guarded<R>(&mut self, what: &str, f: impl FnOnce(&mut App) -> R) -> Option<R> {
        let r = guarded(what, || f(self));
        if r.is_none() {
            self.launcher_fail();
        }
        r
    }

    /// After a panic: the model may be in any state, so it is never called
    /// again — only dropped, itself guarded (a second panic must not take
    /// the bar down either). Caveat `guarded` cannot cover: if
    /// `reply_on_close` panics here AND `OpenLauncher`'s `Drop` (run right
    /// after, dropping `open` at the end of this closure) ALSO panics while
    /// the first one is still unwinding, that is a panic during unwind —
    /// Rust aborts the process then, past any `catch_unwind`. Not expected
    /// (`Drop` only releases local resources: the client watch), so not
    /// specially guarded against.
    fn launcher_fail(&mut self) {
        // Take the launcher OUT first, then release the keyboard:
        // `keyboard_release` is a no-op while `keyboard_wanted()` is true, and that stays true as long
        // as `self.launcher` is `Some` — releasing before the take left the `wl_keyboard`, its keymap
        // and its repeat source resident after a panic closed the launcher. The release must also run
        // when a panic inside `launcher_close` already took the launcher (`None` here).
        // And after the box is dropped: while it lives, a key down on it (the one
        // that panicked) defers the release to a key-up or leave that its dead surface never sends.
        let open = self.launcher.take();
        self.popup.host_mut().touch();
        let was_open = open.is_some();
        // Only one launcher exists: any open prompt is this one, and its model is not read after a panic.
        if let Some(c) = self.clipboard.as_mut() {
            c.password_closed_if_open();
        }
        if let Some(open) = open {
            let _ = guarded("close", move || {
                let mut open = open;
                reply_on_close(open.reply.take(), CloseReason::Error);
            });
        }
        self.keyboard_release();
        self.tools_timer_sync();
        self.processes_timer_sync();
        self.tools_reads_stop();
        if !was_open {
            return;
        }
        log("launcher closed (error)");
        alpheus_paint::memory::release_memory();
    }

    /// From the socket: Toggle/Close answered Done; a second Dmenu while a script is open → Busy.
    pub fn launcher_request(&mut self, qh: &QueueHandle<App>, request: Request, conn: Conn) {
        let qh = qh.clone();
        self.launcher_guarded("request", move |app| app.request_now(&qh, request, conn));
    }

    fn request_now(&mut self, qh: &QueueHandle<App>, request: Request, conn: Conn) {
        // The connection's own accepted_at, not "now": the open latency the
        // daemon logs covers request accepted → first frame, not
        // just the part after this request was fully read.
        let requested_at = conn.accepted_at();
        let open = self.launcher.as_ref().map(|o| opened(&o.model));
        let since_open = self.launcher.as_ref().map_or(Duration::ZERO, |o| o.requested_at.elapsed());
        // The history off or unbound: said before `decide`, so nothing else open is replaced.
        if request == Request::Clipboard
            && let Err(why) = self.clipboard_availability()
        {
            conn.reply(&Reply::Error(why.into()));
            return;
        }
        // No dialect reads this compositor: said before `decide`, so nothing else open is replaced.
        if request == Request::Binds
            && let Some(why) =
                crate::features::tools::binds_refusal(alpheus_common::process::compositor::detect(|k| std::env::var_os(k)).as_ref())
        {
            conn.reply(&Reply::Error(why.into()));
            return;
        }
        let debounced = match request {
            Request::Tools => "launcher: --tools debounced",
            Request::Binds => "launcher: --binds debounced",
            _ => "",
        };
        match decide(request, open, since_open) {
            (Action::OpenScript { prompt, lines, flags }, _) => {
                if self.launcher_is_open() {
                    self.launcher_close(CloseReason::Replaced);
                }
                let config = read_config(&paths::config_dir(), &self.settings.saved.launcher, &mut |m| log(m));
                let model = Launcher::for_dmenu(config, prompt, lines, flags);
                self.launcher_open(qh, model, Some(conn.into_pending()), requested_at);
                watch_client(self);
            }
            (action, reply) => {
                // Answered first: alpheus-launch returns at once, whatever the
                // opening then costs. `decide` never pairs anything but
                // OpenScript (matched above) with None.
                if let Some(reply) = reply {
                    conn.reply(&reply);
                }
                match action {
                    Action::OpenApps => self.launcher_open_apps(qh, requested_at),
                    Action::OpenCalc => self.launcher_open_calc(qh, requested_at),
                    Action::OpenClipboard => {
                        if self.launcher_is_open() {
                            self.launcher_close(CloseReason::Replaced);
                        }
                        self.launcher_open_clipboard(qh, requested_at);
                    }
                    Action::OpenTools => {
                        if self.launcher_is_open() {
                            self.launcher_close(CloseReason::Replaced);
                        }
                        self.launcher_open_tools(qh, requested_at);
                    }
                    Action::OpenBinds => {
                        if self.launcher_is_open() {
                            self.launcher_close(CloseReason::Replaced);
                        }
                        self.launcher_open_binds(qh, requested_at);
                    }
                    Action::OpenProcesses => {
                        if self.launcher_is_open() {
                            self.launcher_close(CloseReason::Replaced);
                        }
                        self.launcher_open_processes(qh, requested_at);
                    }
                    Action::OpenWindows => {
                        if self.launcher_is_open() {
                            self.launcher_close(CloseReason::Replaced);
                        }
                        self.launcher_open_windows(qh, requested_at);
                    }
                    Action::StepWindows => {
                        let stepped = self.launcher.as_mut().is_some_and(|o| o.model.step(1) == Outcome::Redraw);
                        if stepped {
                            self.launcher_redraw();
                        }
                    }
                    Action::Close(reason) => self.launcher_close(reason),
                    // The only `--tools` or `--binds` that does nothing is the one inside the debounce.
                    Action::Nothing if !debounced.is_empty() => log(debounced),
                    Action::Nothing | Action::OpenScript { .. } => {}
                }
            }
        }
    }

    /// Bar button and Toggle: open (reads launcher.toml and the history now, spawns the scan with a new
    /// generation, decides the spawner) or close — unless debounced (`TOGGLE_DEBOUNCE`): a real
    /// double click on the bar button right after opening is ignored the same way a Hyprland
    /// press-bind refire is.
    pub fn launcher_toggle(&mut self, qh: &QueueHandle<App>) {
        let qh = qh.clone();
        self.launcher_guarded("toggle", move |app| {
            if app.launcher_is_open() {
                let since_open = app.launcher.as_ref().map_or(Duration::ZERO, |o| o.requested_at.elapsed());
                if !toggle_is_debounced(since_open) {
                    app.launcher_close(CloseReason::Toggle);
                }
            } else {
                app.launcher_open_apps(&qh, Instant::now());
            }
        });
    }

    /// `--calc`: the calculator alone. No scan, no history; the `$PATH` is read for the copy
    /// command's lookup only.
    fn launcher_open_calc(&mut self, qh: &QueueHandle<App>, requested_at: Instant) {
        let config = read_config(&paths::config_dir(), &self.settings.saved.launcher, &mut |m| log(m));
        let mut model = Launcher::for_calc(config);
        model.path_dirs = ScanEnv::from_env(|k| std::env::var_os(k)).path_dirs;
        self.launcher_open(qh, model, None, requested_at);
    }

    /// `--clipboard`: the history alone. No scan, no `$PATH`; the rows are a snapshot of the history.
    pub(crate) fn launcher_open_clipboard(&mut self, qh: &QueueHandle<App>, requested_at: Instant) {
        let config = read_config(&paths::config_dir(), &self.settings.saved.launcher, &mut |m| log(m));
        let model = Launcher::for_clipboard(config, self.clipboard.as_ref().map(|c| c.rows()).unwrap_or_default());
        self.launcher_open(qh, model, None, requested_at);
    }

    /// `--windows`: the window switcher. No scan, no history, no `$PATH`.
    fn launcher_open_windows(&mut self, qh: &QueueHandle<App>, requested_at: Instant) {
        let config = read_config(&paths::config_dir(), &self.settings.saved.launcher, &mut |m| log(m));
        let model = Launcher::for_windows(config, toplevels(&self.bar.compositor));
        self.launcher_open(qh, model, None, requested_at);
    }

    /// The app launcher. The scan's environment is read once, here: its $PATH is also the one
    /// activation checks programs against (`RunContext::path_dirs`, via `open.model.path_dirs`, the
    /// single copy), so the launcher never says "found" for a list and "missing" for a launch. It is
    /// set on the model BEFORE `launcher_open`, which keeps it as is for the app launcher, and not
    /// read again inside it.
    pub(crate) fn launcher_open_apps(&mut self, qh: &QueueHandle<App>, requested_at: Instant) {
        let config = read_config(&paths::config_dir(), &self.settings.saved.launcher, &mut |m| log(m));
        let sources = config.sources.clone();
        let now = alpheus_common::local_time::unix_secs();
        let history = load_history(&config, now);
        let env = ScanEnv::from_env(|k| std::env::var_os(k))
            .with_recent(RecentPlan::from_env(|k| std::env::var_os(k), config.files.recent_files));
        let (tools, folder) = self.tools_catalog(&config, false);
        let mut model = apps_open_model(config, toplevels(&self.bar.compositor), (history, now), &self.bar.config.font);
        model.path_dirs = env.path_dirs.clone();
        model.queries_path = queries::path_for(model.config.files.query_history, &paths::state_dir());
        // No plan to read (no home): nothing will come, so the list is empty rather than scanning.
        if model.files_on() && env.recent.is_none() {
            model.set_recent(Vec::new());
        }
        // The Tools entries rank in the typed search and the `/` prefix jumps in (rebuilt at each open).
        model.set_tools(tools);
        model.set_tools_folder(folder);
        // `timer 15m tea` only with the `timer` module on.
        model.offer_timer(self.timer.enabled);
        // The `"` prefix only with the history on and bound; else a bare `"` says why.
        model.claim_clipboard(clipboard_state(self), || self.clipboard.as_ref().map(|c| c.rows()).unwrap_or_default());
        // The `;` prefix only when `snippets.toml` holds at least one valid snippet (read at open,
        // dropped at close).
        let snippets = read_snippets(&paths::config_dir(), &mut |m| log(m));
        if !snippets.is_empty() {
            model.set_snippets(snippets);
        }
        self.launcher_open(qh, model, None, requested_at);
        let Some(open) = self.launcher.as_mut() else { return };
        let generation = open.generation;
        let Some(tx) = self.mail.clone() else { return };
        // Sources: read after the apps on the same thread; no plan, no cost.
        let plan = (!sources.is_empty()).then(|| SourcePlan { sources, exec: self.exec.clone() });
        // How long the scan this reopen is about to wait on (if refused) has
        // already been running: computed BEFORE `spawn_scan`, which is the
        // one call that would start a brand new one.
        let running_for = self.scan_started.map(|t| t.elapsed());
        match start_scan(env, plan, tx, generation) {
            Ok(()) => {
                self.scan_started = Some(Instant::now());
                log("launcher scan: started");
            }
            Err(e) if !scan_refusal_is_an_error(e.kind(), running_for) => {
                // A quick reopen while the previous open's scan is still
                // running (`spawn_scan` allows only one at a time): no
                // second scan started, no message shown — the box keeps the
                // windows and history it already has, and will adopt that
                // scan's catalog whenever it arrives (`catalog_is_current`),
                // whatever generation it carries. Nothing to redraw either:
                // nothing changed yet.
                log("launcher scan: a scan is already running, waiting for it");
            }
            Err(e) => {
                // Either a genuine refusal (not WouldBlock), or a scan that
                // has been stuck long enough to call it so (e.g. a hung
                // mount): the box keeps the windows and history it already
                // has, a message replaces the (empty) catalog, one log
                // line — never closed, never retried in a loop.
                log(&format!("launcher scan: {word}", word = alpheus_base::log::error_word(&e)));
                if let Some(open) = self.launcher.as_mut() {
                    scan_failed(&mut open.model, &e);
                }
                self.launcher_redraw();
            }
        }
    }

    /// The Shield picker: a script menu the daemon owns, opened for `pending` (the
    /// `--shield allow` client). Another script menu open answers it Busy, as a second `--dmenu`
    /// would; an app launcher or the switcher is replaced.
    pub(crate) fn launcher_open_picker(
        &mut self,
        qh: &QueueHandle<App>,
        lines: Vec<String>,
        ids: Vec<(u32, String)>,
        pending: crate::shell::socket::pending::Pending,
    ) {
        let qh = qh.clone();
        // A panic inside: the client it held is dropped (it reads a closed connection, exit 2).
        self.launcher_guarded("picker", move |app| {
            if app.launcher.as_ref().is_some_and(|o| opened(&o.model) == Opened::Script) {
                pending.reply(&Reply::Busy);
                return;
            }
            if app.launcher_is_open() {
                app.launcher_close(CloseReason::Replaced);
            }
            let config = read_config(&paths::config_dir(), &app.settings.saved.launcher, &mut |m| log(m));
            let flags = DmenuFlags { index: true, ..DmenuFlags::default() };
            let model = Launcher::for_dmenu(config, Some(alpheus_shield::shield::PICKER_PROMPT.into()), lines, flags);
            app.launcher_open(&qh, model, Some(pending), Instant::now());
            if let Some(open) = app.launcher.as_mut() {
                open.owner = ScriptOwner::Shield(ids);
            }
            watch_client(app);
        });
    }
}

/// Pushes the compositor's current windows to an open launcher: called at most once per
/// `dispatch()` pass (`startup::WindowsFeed`), never once per `Msg::Compositor`:
/// `Launcher::set_windows` is not cheap, and a burst (e.g. niri) can carry several in one pass.
pub(crate) fn launcher_windows_changed(app: &mut App) {
    if !feeds_windows(app.launcher.as_ref().map(|o| &o.model)) {
        return;
    }
    app.launcher_guarded("windows", |app| {
        let windows = toplevels(&app.bar.compositor);
        if app.launcher.as_mut().is_some_and(|open| adopt_windows(&mut open.model, windows)) {
            app.launcher_redraw();
        }
    });
}

/// The client watch's callback, when a dmenu client's fd is readable or hung up: a client that is
/// gone closes the box, nobody left to answer.
fn client_check(app: &mut App) {
    app.launcher_guarded("client", |app| {
        if app.launcher.as_mut().is_some_and(|open| open.client_hung_up()) {
            app.launcher_close(CloseReason::Close);
        }
    });
}

/// Watches the open script menu's client: edge-triggered (a client that half-closed after sending
/// stays readable forever: level-triggered would spin the loop). Removed when the launcher is dropped.
fn watch_client(app: &mut App) {
    let Some(handle) = app.loop_handle.clone() else { return };
    let Some(open) = app.launcher.as_mut() else { return };
    let Some(pending) = open.reply.as_ref() else { return };
    let fd = match pending.fd().try_clone_to_owned() {
        Ok(fd) => fd,
        Err(e) => {
            log(&format!("launcher: client watch: {word}", word = alpheus_base::log::error_word(&e)));
            return;
        }
    };
    let source = Generic::new(fd, Interest::READ, Mode::Edge);
    match handle.insert_source(source, |_, _, app: &mut App| {
        client_check(app);
        Ok(PostAction::Continue)
    }) {
        Ok(token) => open.set_client_watch(handle, token),
        Err(e) => log(&format!("launcher: client watch: {}", alpheus_base::log::error_word(&e.error))),
    }
}

#[cfg(test)]
mod tests;
