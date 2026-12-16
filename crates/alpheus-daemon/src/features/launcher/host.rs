//! The launcher as one feature: socket requests decided purely (`decide`), the bar button, the
//! scan's catalog, the compositor's windows and a dmenu client's hang-up, every entry point behind
//! `guarded`: a launcher error closes the launcher, never the bar.

use crate::compositor::Toplevel;
use crate::config::FontConfig;
use crate::features::launcher::config::{LauncherConfig, config_path};
use crate::features::launcher::files::recent::RecentPlan;
use crate::features::launcher::history::History;
use crate::features::launcher::model::{Launcher, Origin, Outcome};
use crate::features::launcher::queries;
use crate::features::launcher::scan::{Catalog, ScanEnv, SourcePlan};
use crate::features::launcher::socket::Conn;
use crate::features::launcher::sources::Entries;
use crate::features::launcher::surface::{CloseReason, history_path_for, reply_on_close};
use crate::features::launcher::symbols;
use crate::log::write as log;
use crate::state::Feed;
use crate::wayland::App;
use alpheus_common::launcher_ipc::{DmenuFlags, Reply, Request};
use alpheus_common::paths;
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::{Interest, Mode, PostAction};
use smithay_client_toolkit::reexports::client::QueueHandle;
use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

/// How long a scan `spawn_scan` refused (`WouldBlock`) must have been
/// running before a reopen shows the "could not scan" message instead of
/// waiting quietly for it: a normal scan finishes well
/// under this (bounded file counts and depth); one still going past
/// it is more likely stuck (a hung NFS/FUSE mount) than merely slow, and
/// the daemon's own `REQUEST_DEADLINE` already uses the same order of
/// magnitude for "too long" elsewhere on this socket.
const SCAN_STUCK_AFTER: Duration = Duration::from_secs(2);

/// How long after the launcher opens a Toggle is still ignored
/// (pinned by `a_toggle_within_the_debounce_window_is_ignored_but_still_acked`): with a press bind, Hyprland fires the bind a second time on
/// release once the launcher has grabbed the keyboard, so a second Toggle
/// lands here a few ms to ~200 ms after the open and would otherwise close
/// the box right back. Ignoring it is what keeps the press bind usable — a
/// release bind misses whenever the user lets go of Super before Space.
pub(crate) const TOGGLE_DEBOUNCE: Duration = Duration::from_millis(250);

/// Whether a Toggle arriving `since_open` after the launcher opened must be
/// ignored rather than close it (see `TOGGLE_DEBOUNCE`). A real double click
/// on the bar button within the window is treated the same way — ignored,
/// not a bug.
pub(crate) fn toggle_is_debounced(since_open: Duration) -> bool {
    since_open < TOGGLE_DEBOUNCE
}

fn guarded_with<R>(what: &str, f: impl FnOnce() -> R, log: &mut dyn FnMut(&str)) -> Option<R> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(r) => Some(r),
        Err(_) => {
            log(&format!("launcher error in {what}"));
            None
        }
    }
}

/// Runs `f`, catching a panic: logs `"launcher error in <what>"` — never the panic's message, which
/// can quote the query, a menu line or a password (the daemon's panic hook logs the place) — and
/// returns None.
pub fn guarded<R>(what: &str, f: impl FnOnce() -> R) -> Option<R> {
    guarded_with(what, f, &mut |m| log(m))
}

/// What the daemon does with a request, decided purely (tested without Wayland).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Nothing,
    OpenApps,
    /// `--calc`: the calculator, with no scan.
    OpenCalc,
    /// `--windows`: the window switcher, with no scan.
    OpenWindows,
    /// `--clipboard`: the history alone, replacing any other open launcher.
    OpenClipboard,
    /// `--tools`: the Tools menu alone, replacing any other open launcher.
    OpenTools,
    /// `--binds`: the Tools menu's Keybindings level alone, replacing any other open launcher.
    OpenBinds,
    /// `--kill`: the kill list alone, replacing any other open launcher.
    OpenProcesses,
    /// `--windows` while the switcher is open: select the next window.
    StepWindows,
    Close(CloseReason),
    /// Replaces an open app launcher (closed with CloseReason::Replaced) or opens fresh;
    /// the connection is kept (`Conn::into_pending`) for the answer.
    OpenScript {
        prompt: Option<String>,
        lines: Vec<String>,
        flags: DmenuFlags,
    },
}

/// Who a script menu's answer belongs to: a client's `--dmenu` (the chosen line goes back to it), or the
/// daemon's own Shield picker (the chosen position runs `allow` for that device's id, announced by its
/// name; nothing else ever does: the ids never reach the box).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum ScriptOwner {
    #[default]
    Client,
    Shield(Vec<(u32, String)>),
}

/// What is open, for `decide`: the app launcher (the calculator counts as one), a script menu, the
/// window switcher, the clipboard history, the Tools menu, its Keybindings level, or the kill list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opened {
    Apps,
    Script,
    Switcher,
    Clipboard,
    Tools,
    /// The Tools menu on its Keybindings level, opened by `--binds` or from the menu.
    Binds,
    Processes,
}

/// The open model's kind.
pub fn opened(model: &Launcher) -> Opened {
    if model.is_script() {
        Opened::Script
    } else if model.is_switcher() {
        Opened::Switcher
    } else if model.mode == crate::features::launcher::matching::Mode::Clipboard {
        Opened::Clipboard
    } else if model.mode == crate::features::launcher::matching::Mode::Processes {
        Opened::Processes
    } else if model.at_binds() {
        Opened::Binds
    } else if model.mode == crate::features::launcher::matching::Mode::Tools {
        // A Mod+Space open that jumped in with `/` counts: `--tools` closes it.
        Opened::Tools
    } else {
        Opened::Apps
    }
}

/// open: None (closed), else what is open (`Opened`). `since_open` is the time elapsed
/// since the launcher opened (ignored when `open` is None). The Reply, when Some, is sent at once
/// on this connection: Toggle/Close/Calc → Done (Toggle and Calc close an open script launcher: its own client gets
/// Cancelled through launcher_close, unless debounced — see `TOGGLE_DEBOUNCE`); Dmenu while a script
/// is open → (Nothing, Some(Busy)); Dmenu otherwise → (OpenScript, None).
// one row per (request, state): the toggles repeat their bodies on purpose, each row kept beside its comment.
#[allow(clippy::match_same_arms)]
pub fn decide(request: Request, open: Option<Opened>, since_open: Duration) -> (Action, Option<Reply>) {
    match (request, open) {
        (Request::Toggle, None) => (Action::OpenApps, Some(Reply::Done)),
        // A second `--calc` closes the calculator, as a Toggle does, with the same debounce
        // against a re-fired press bind.
        (Request::Calc, None) => (Action::OpenCalc, Some(Reply::Done)),
        (Request::Calc, Some(_)) if toggle_is_debounced(since_open) => (Action::Nothing, Some(Reply::Done)),
        (Request::Calc, Some(_)) => (Action::Close(CloseReason::Toggle), Some(Reply::Done)),
        // A repeated `--windows` (Alt+Tab held) steps to the next window, except within the debounce of the
        // switcher's own open (a press-bind refire would move the selection off the previous window).
        (Request::Windows, Some(Opened::Switcher)) if toggle_is_debounced(since_open) => (Action::Nothing, Some(Reply::Done)),
        (Request::Windows, Some(Opened::Switcher)) => (Action::StepWindows, Some(Reply::Done)),
        // From nothing, an app launcher or a script menu: the switcher replaces it, as a script does.
        (Request::Windows, _) => (Action::OpenWindows, Some(Reply::Done)),
        // `--clipboard` toggles the history (with the same debounce against a re-fired press bind)
        // and replaces anything else open, as `--windows` does.
        (Request::Clipboard, None) => (Action::OpenClipboard, Some(Reply::Done)),
        (Request::Clipboard, Some(Opened::Clipboard)) if toggle_is_debounced(since_open) => (Action::Nothing, Some(Reply::Done)),
        (Request::Clipboard, Some(Opened::Clipboard)) => (Action::Close(CloseReason::Toggle), Some(Reply::Done)),
        (Request::Clipboard, Some(_)) => (Action::OpenClipboard, Some(Reply::Done)),
        // `--tools` toggles the menu (with the debounce against a re-fired press
        // bind) and replaces anything else open, as `--clipboard` does.
        (Request::Tools, None) => (Action::OpenTools, Some(Reply::Done)),
        (Request::Tools, Some(Opened::Tools | Opened::Binds)) if toggle_is_debounced(since_open) => (Action::Nothing, Some(Reply::Done)),
        (Request::Tools, Some(Opened::Tools | Opened::Binds)) => (Action::Close(CloseReason::Toggle), Some(Reply::Done)),
        (Request::Tools, Some(_)) => (Action::OpenTools, Some(Reply::Done)),
        // `--binds` toggles the Keybindings level alone the same way, and replaces anything else
        // open, the Tools menu at another level included.
        (Request::Binds, None) => (Action::OpenBinds, Some(Reply::Done)),
        (Request::Binds, Some(Opened::Binds)) if toggle_is_debounced(since_open) => (Action::Nothing, Some(Reply::Done)),
        (Request::Binds, Some(Opened::Binds)) => (Action::Close(CloseReason::Toggle), Some(Reply::Done)),
        (Request::Binds, Some(_)) => (Action::OpenBinds, Some(Reply::Done)),
        // `--kill` toggles the list (with the same debounce) and replaces anything else open.
        (Request::Kill, None) => (Action::OpenProcesses, Some(Reply::Done)),
        (Request::Kill, Some(Opened::Processes)) if toggle_is_debounced(since_open) => (Action::Nothing, Some(Reply::Done)),
        (Request::Kill, Some(Opened::Processes)) => (Action::Close(CloseReason::Toggle), Some(Reply::Done)),
        (Request::Kill, Some(_)) => (Action::OpenProcesses, Some(Reply::Done)),
        // The socket still answers Done (alpheus-launch must exit 0), but no Close
        // action: the Hyprland press-bind refire must not take the box right back down.
        (Request::Toggle, Some(_)) if toggle_is_debounced(since_open) => (Action::Nothing, Some(Reply::Done)),
        (Request::Toggle, Some(_)) => (Action::Close(CloseReason::Toggle), Some(Reply::Done)),
        (Request::Close, None) => (Action::Nothing, Some(Reply::Done)),
        (Request::Close, Some(_)) => (Action::Close(CloseReason::Close), Some(Reply::Done)),
        (Request::Dmenu { .. }, Some(Opened::Script)) => (Action::Nothing, Some(Reply::Busy)),
        (Request::Dmenu { prompt, lines, flags }, _) => (Action::OpenScript { prompt, lines, flags }, None),
        // Not the launcher's: `watch_connection` answers them
        // before they could reach here. Answered all the same, never a panic.
        (
            Request::Dnd(_)
            | Request::DndOn(_)
            | Request::ClearNotifications
            | Request::FailedRefresh
            | Request::Osd(_)
            | Request::Quick(_)
            | Request::Timer(_)
            | Request::Notes
            | Request::ClipboardClear
            | Request::Power
            | Request::Outputs
            | Request::OutputsTry(_)
            | Request::OutputsKeep
            | Request::OutputsRevert
            | Request::Shield(_)
            | Request::Capture(_)
            | Request::Wallpaper(_)
            | Request::Read(_)
            | Request::Dictate(_)
            | Request::Center(_),
            _,
        ) => (Action::Nothing, Some(Reply::Error("not a launcher request".into()))),
    }
}

/// The launcher's state after `action`.
pub fn open_after(open: Option<Opened>, action: &Action) -> Option<Opened> {
    match action {
        Action::Nothing | Action::StepWindows => open,
        // The calculator is not a script: it stands for the apps' state (Dmenu replaces it).
        Action::OpenApps | Action::OpenCalc => Some(Opened::Apps),
        Action::Close(_) => None,
        Action::OpenScript { .. } => Some(Opened::Script),
        Action::OpenWindows => Some(Opened::Switcher),
        Action::OpenClipboard => Some(Opened::Clipboard),
        Action::OpenTools => Some(Opened::Tools),
        Action::OpenBinds => Some(Opened::Binds),
        Action::OpenProcesses => Some(Opened::Processes),
    }
}

/// A finished scan is for the open launcher if its generation is the open
/// one's (the normal case), or — a quick reopen while the previous open's
/// scan is still running: `spawn_scan` allows only one scan
/// at a time, so a reopen whose own attempt was refused (`WouldBlock`,
/// `launcher_open_apps`) never starts a second one — if the open launcher
/// has not received a catalog of its own yet, whatever arrives next can
/// only be that same in-flight scan's answer, whichever generation it
/// carries.
pub fn catalog_is_current(open: Option<(u64, bool)>, generation: u64) -> bool {
    match open {
        Some((g, has_catalog)) => g == generation || !has_catalog,
        None => false,
    }
}

/// Whether a source delivery is for the open launcher: the catalog's rule (`catalog_is_current`),
/// on an app launcher only (a script menu has no use for entries).
///
/// Two narrow races remain, both harmless. An open with no entries yet adopts whatever delivery
/// comes first: if the previous open's run lands, then its own (a reopen after that run ended but
/// before it was delivered), the open takes both, the second replacing the first — the same
/// sources, read twice. And the scan thread's "the previous open's are still being read" log
/// assumes the refused thread is the later one: an earlier open's thread that lost the race to the
/// next open's (it delivered its apps, then stalled before claiming the run) logs it too, though
/// the run in flight is then the next open's — the one the open launcher adopts anyway. The log
/// can name the wrong open, never the entries shown.
pub fn entries_are_current(open: Option<(u64, bool)>, takes_entries: bool, generation: u64) -> bool {
    takes_entries && catalog_is_current(open, generation)
}

/// Whether a scan refusal (`spawn_scan`'s `Err`) is shown as an error in the
/// box: any refusal other than `WouldBlock`, right away — `WouldBlock` only
/// once the scan it is waiting on has been running at least `SCAN_STUCK_AFTER`
/// (`running_for`, `None` when no scan is known to be in flight at all).
/// A quick close-then-reopen while a normal scan is still finishing must
/// look like nothing happened, not like a failure; one that has run
/// suspiciously long deserves to say so.
pub(crate) fn scan_refusal_is_an_error(kind: io::ErrorKind, running_for: Option<Duration>) -> bool {
    kind != io::ErrorKind::WouldBlock || running_for.is_some_and(|d| d >= SCAN_STUCK_AFTER)
}

/// launcher.toml from `config_dir`: absent → defaults silently, invalid → defaults + one `log` call;
/// each bound a valid file went past (`LauncherConfig::notes`) is logged too, at each open.
pub(crate) fn read_config(config_dir: &Path, log: &mut dyn FnMut(&str)) -> LauncherConfig {
    let (config, warning) = LauncherConfig::load(&config_path(config_dir));
    if let Some(w) = warning {
        log(&w);
    }
    for note in &config.notes {
        log(note);
    }
    config
}

/// The model of an apps open: the app launcher, with the Nerd glyphs on when the bar's font is a
/// Nerd Font (read at each open).
fn apps_open_model(config: LauncherConfig, windows: Vec<Toplevel>, (history, now): (History, u64), font: &FontConfig) -> Launcher {
    let mut model = Launcher::for_apps(config, windows, history, now);
    model.nerd = symbols::nerd_on(font);
    model.home = std::env::var("HOME").ok().filter(|h| h.starts_with('/'));
    model
}

/// Whether a scan's deliveries (catalog, entries) are for this model: by how the open began, not
/// by its current mode (`Origin`), so a `/` jump into the Tools menu and back keeps them; a
/// `--tools` open, a script menu, the calculator or the switcher take none.
pub(crate) fn takes_scan_deliveries(model: &Launcher) -> bool {
    model.origin == Origin::Apps
}

/// Only an app launcher (and the switcher) is fed the compositor's windows: the other menus have
/// nothing to rank them against.
pub(crate) fn feeds_windows(open: Option<&Launcher>) -> bool {
    open.is_some_and(|m| m.origin == Origin::Apps || m.is_switcher())
}

/// Whether `Launcher::set_windows` is worth calling: it rebuilds the
/// ranker's per-window facts and refilters, so a feed that would deliver the
/// same list already fed (`current`) is skipped rather than paid for again.
pub(crate) fn windows_changed(current: &[Toplevel], new: &[Toplevel]) -> bool {
    current != new
}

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

pub(crate) fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The history file of `config` (empty with the history off or no state dir), its warning logged.
pub(crate) fn load_history(config: &LauncherConfig, now: u64) -> History {
    match history_path_for(config, &paths::state_dir()) {
        Some(path) => {
            let (h, warning) = History::load(&path, config.history, now);
            if let Some(w) = warning {
                log(&w);
            }
            h
        }
        None => History::empty(0),
    }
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
        crate::memory::release_memory();
    }

    fn launcher_toplevels(&self) -> Vec<Toplevel> {
        match &self.bar.compositor {
            Feed::Ready(c) => c.toplevels.clone(),
            _ => Vec::new(),
        }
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
                crate::features::launcher::tools::app::binds_refusal(alpheus_common::compositor::detect(|k| std::env::var_os(k)).as_ref())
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
                let config = read_config(&paths::config_dir(), &mut |m| log(m));
                let model = Launcher::for_dmenu(config, prompt, lines, flags);
                self.launcher_open(qh, model, Some(conn.into_pending()), requested_at);
                self.launcher_watch_client();
            }
            (action, reply) => {
                // Answered first: alpheus-launch returns at once, whatever the
                // opening then costs. `decide` never pairs anything but
                // OpenScript (matched above) with None, so `reply` has no
                // reachable `None` case.
                conn.reply(&reply.expect("decide: only OpenScript answers None, matched above"));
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

    /// The open's keyboard: the kept one, or a new one when a dead key was left half typed (SCTK never
    /// resets its compose state: the first `e` would come out `é`). Dropping it re-parses the
    /// locale's Compose table, which only that rare open pays.
    pub(super) fn launcher_keyboard_acquire(&mut self, qh: &QueueHandle<App>) {
        if self.keyboard.composing.take() {
            self.keyboard_lost();
        }
        self.keyboard_acquire(qh);
    }

    /// `--calc`: the calculator alone. No scan, no history; the `$PATH` is read for the copy
    /// command's lookup only.
    fn launcher_open_calc(&mut self, qh: &QueueHandle<App>, requested_at: Instant) {
        let config = read_config(&paths::config_dir(), &mut |m| log(m));
        let mut model = Launcher::for_calc(config);
        model.path_dirs = ScanEnv::from_env(|k| std::env::var_os(k)).path_dirs;
        self.launcher_open(qh, model, None, requested_at);
    }

    /// `--clipboard`: the history alone. No scan, no `$PATH`; the rows are a snapshot of the history.
    pub(crate) fn launcher_open_clipboard(&mut self, qh: &QueueHandle<App>, requested_at: Instant) {
        let config = read_config(&paths::config_dir(), &mut |m| log(m));
        let model = Launcher::for_clipboard(config, self.clipboard.as_ref().map(|c| c.rows()).unwrap_or_default());
        self.launcher_open(qh, model, None, requested_at);
    }

    /// `--windows`: the window switcher. No scan, no history, no `$PATH`.
    fn launcher_open_windows(&mut self, qh: &QueueHandle<App>, requested_at: Instant) {
        let config = read_config(&paths::config_dir(), &mut |m| log(m));
        let model = Launcher::for_windows(config, self.launcher_toplevels());
        self.launcher_open(qh, model, None, requested_at);
    }

    /// The app launcher. The scan's environment is read once, here: its $PATH is also the one
    /// activation checks programs against (`RunContext::path_dirs`, via `open.model.path_dirs`, the
    /// single copy), so the launcher never says "found" for a list and "missing" for a launch. It is
    /// set on the model BEFORE `launcher_open`, which keeps it as is for the app launcher, and not
    /// read again inside it.
    pub(crate) fn launcher_open_apps(&mut self, qh: &QueueHandle<App>, requested_at: Instant) {
        let config = read_config(&paths::config_dir(), &mut |m| log(m));
        let sources = config.sources.clone();
        let now = unix_now();
        let history = load_history(&config, now);
        let env = ScanEnv::from_env(|k| std::env::var_os(k))
            .with_recent(RecentPlan::from_env(|k| std::env::var_os(k), config.files.recent_files));
        let (tools, folder) = self.tools_catalog(&config, false);
        let mut model = apps_open_model(config, self.launcher_toplevels(), (history, now), &self.bar.config.font);
        model.path_dirs = env.path_dirs.clone();
        model.queries_path = queries::path_for(model.config.files.query_history, &paths::state_dir());
        // No plan to read (no home): nothing will come, so the list is empty rather than scanning.
        if model.files_on() && env.recent.is_none() {
            model.set_recent(Vec::new());
        }
        // The Tools entries rank in the typed search and the `/` prefix jumps in (rebuilt at each open).
        model.set_tools(tools);
        model.set_tools_folder(folder);
        // The `"` prefix only with the history on and bound.
        if self.clipboard_availability().is_ok() {
            model.clipboard = true;
            model.set_clips(self.clipboard.as_ref().map(|c| c.rows()).unwrap_or_default());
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
                log(&format!("launcher scan: {word}", word = crate::log::error_word(&e)));
                if let Some(open) = self.launcher.as_mut() {
                    scan_failed(&mut open.model, &e);
                }
                self.launcher_redraw();
            }
        }
    }

    pub fn launcher_catalog(&mut self, generation: u64, catalog: Catalog) {
        // At most one scan runs at a time (`scan::spawn_scan`): whatever
        // arrives here, the one it was in flight for is now done.
        self.scan_started = None;
        self.launcher_guarded("catalog", move |app| {
            let open = app.launcher.as_ref().map(|o| (o.generation, o.model.catalog.is_some()));
            let takes = app.launcher.as_ref().is_some_and(|o| takes_scan_deliveries(&o.model));
            if !takes || !catalog_is_current(open, generation) {
                // Closed, or reopened and already fed its own: a stale scan
                // — give its pages back, nothing to hold onto it for.
                drop(catalog);
                crate::memory::release_memory();
                return;
            }
            if let Some(open) = app.launcher.as_mut() {
                open.model.set_catalog(catalog);
            }
            app.launcher_redraw();
        });
    }

    /// An open's source entries, its second delivery: adopted under
    /// `entries_are_current`, else dropped. One log line — how many, how long after the request —
    /// never a line.
    pub fn launcher_entries(&mut self, generation: u64, entries: Entries) {
        self.launcher_guarded("entries", move |app| {
            let open = app.launcher.as_ref().map(|o| (o.generation, o.model.entries.is_some()));
            let takes = app.launcher.as_ref().is_some_and(|o| takes_scan_deliveries(&o.model));
            if !entries_are_current(open, takes, generation) {
                drop(entries);
                crate::memory::release_memory();
                return;
            }
            let Some(open) = app.launcher.as_mut() else { return };
            log(&format!(
                "launcher sources: {} entries, {} ms after the request",
                entries.items.len(),
                open.requested_at.elapsed().as_millis()
            ));
            open.model.set_entries(entries);
            app.launcher_redraw();
        });
    }

    /// Pushes the compositor's current windows to an open launcher — called
    /// at most once per `dispatch()` pass (`startup::WindowsFeed`),
    /// never once per `Msg::Compositor`: `Launcher::set_windows` is not
    /// cheap, and a burst (e.g. niri) can carry several in one pass.
    pub fn launcher_windows_changed(&mut self) {
        if !feeds_windows(self.launcher.as_ref().map(|o| &o.model)) {
            return;
        }
        self.launcher_guarded("windows", |app| {
            let windows = app.launcher_toplevels();
            let Some(open) = app.launcher.as_mut() else { return };
            if !windows_changed(&open.model.windows, &windows) {
                return; // unchanged since the last feed
            }
            open.model.set_windows(windows);
            app.launcher_redraw();
        });
    }

    /// Called by the client watch `launcher_watch_client` inserts below, when a dmenu client's fd is
    /// readable or hung up.
    pub fn launcher_client_check(&mut self) {
        self.launcher_guarded("client", |app| {
            let gone = app.launcher.as_ref().and_then(|o| o.reply.as_ref()).is_some_and(|p| p.hung_up());
            if gone {
                log("launcher: the dmenu client hung up");
                if let Some(open) = app.launcher.as_mut() {
                    open.reply = None; // nobody to answer
                }
                app.launcher_close(CloseReason::Close);
            }
        });
    }

    /// Watches the open script menu's client: edge-triggered (a client that
    /// half-closed after sending stays readable forever: level-triggered
    /// would spin the loop). Removed when the launcher is dropped.
    /// The Shield picker: a script menu the daemon owns, opened for `pending` (the
    /// `--shield allow` client). Another script menu open answers it Busy, as a second `--dmenu`
    /// would; an app launcher or the switcher is replaced.
    pub(crate) fn launcher_open_picker(
        &mut self,
        qh: &QueueHandle<App>,
        lines: Vec<String>,
        ids: Vec<(u32, String)>,
        pending: crate::features::launcher::socket::Pending,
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
            let config = read_config(&paths::config_dir(), &mut |m| log(m));
            let flags = DmenuFlags { index: true, ..DmenuFlags::default() };
            let model = Launcher::for_dmenu(config, Some(crate::shield::PICKER_PROMPT.into()), lines, flags);
            app.launcher_open(&qh, model, Some(pending), Instant::now());
            if let Some(open) = app.launcher.as_mut() {
                open.owner = ScriptOwner::Shield(ids);
            }
            app.launcher_watch_client();
        });
    }

    fn launcher_watch_client(&mut self) {
        let Some(handle) = self.loop_handle.clone() else { return };
        let Some(open) = self.launcher.as_mut() else { return };
        let Some(pending) = open.reply.as_ref() else { return };
        let fd = match pending.fd().try_clone_to_owned() {
            Ok(fd) => fd,
            Err(e) => {
                log(&format!("launcher: client watch: {word}", word = crate::log::error_word(&e)));
                return;
            }
        };
        let source = Generic::new(fd, Interest::READ, Mode::Edge);
        match handle.insert_source(source, |_, _, app: &mut App| {
            app.launcher_client_check();
            Ok(PostAction::Continue)
        }) {
            Ok(token) => open.set_client_watch(handle, token),
            Err(e) => log(&format!("launcher: client watch: {}", crate::log::error_word(&e.error))),
        }
    }
}

mod scan_mail;
pub use scan_mail::launcher_scan_mail;
pub use scan_mail::start_loader;
use scan_mail::start_scan;

#[cfg(test)]
mod tests;
