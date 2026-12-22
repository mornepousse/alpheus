//! Assembling the daemon, and taking it down again.
//!
//! In order: the panic hook, the signals, the instance lock, the configuration, the fonts, the
//! Wayland connection, the event loop (calloop), then only the sources the configured modules need
//! (`wanted`: the compositor, the sound child, the D-Bus domains, the resources timer, the
//! watches). `main_loop` dispatches, and `on_bar_message` is where a source's message reaches the
//! bar, the hooks and the features that listen before it. `shut_down` is the mirror image: it
//! saves the notepad, restores a displays trial, stops the commands it still owns, and lets the
//! lock go.
//!
//! Never:
//! - start a source a module did not ask for: a module that is not in `modules` costs nothing, and
//!   the memory suite's `startup_pss_per_source` measures each one;
//! - install the panic hook late: `the_panic_hook_is_installed_before_anything_else` pins it as the
//!   first call of `run`, before any thread exists;
//! - feed the listeners out of order: `on_bar_message_feeds_the_battery_alerts`,
//!   `hooks_read_a_message_before_the_privacy_feed` and
//!   `a_resources_tick_repaints_only_an_open_popup_after_applying_the_reading` pin who reads a
//!   message before the bar keeps it;
//! - arm the displays timer before the loop exists, or drop the app before a trial is restored
//!   (`the_displays_timer_is_synced_once_the_loop_exists`,
//!   `the_displays_are_restored_before_the_app_is_dropped`);
//! - resolve the theme before the watch and the portal are up
//!   (`the_startup_theme_is_resolved_again_after_the_watch_and_the_portal`), or start the hooks
//!   before the launcher's socket is watched (`hooks_start_after_the_launcher_socket_watch`);
//! - lose what was typed, or leave a command running, at shutdown
//!   (`shutting_down_closes_and_saves_the_pad`,
//!   `a_shield_action_is_never_a_capture_and_shutdown_stops_the_commands`);
//! - drop a released keyboard inside the dispatch
//!   (`a_released_keyboard_is_retired_then_dropped_after_the_dispatch`, and `retired.rs` for why).
//!
//! The headless suite (`tests/headless_session.rs`) runs this file against a disposable Sway; its
//! pure decisions (`wanted`, the tick's arithmetic) have tests of their own.
//!
//! See: docs/ARCHITECTURE.md ("Entry points", "Threads"), docs/tour.md, docs/cli.md (the exit
//! codes and the lock), docs/measurements.md (the per-source figures).

use crate::clock::{self, LocalTime};
use crate::config::{BarConfig, ModuleId, OsdConfig, ResourcesConfig};
use crate::features::launcher::sources::Entries;
use crate::features::launcher::{launcher_scan_mail, scan::Catalog};
use crate::features::tools::{Counts, StateJob};
use crate::features::wallpaper::WallpaperConfig;
use crate::lock;
use crate::modules::{Needs, needs_of};
use crate::nonblocking::NonBlocking;
use crate::painter::Fonts;
use crate::pipewire::Scope;
use crate::session_bus::bus::SessionBus;
use crate::session_bus::router::{Tray, TrayOutput};
use crate::shell::overlay::CloseReason;
use crate::shell::socket::Server;
use crate::shell::socket::glue::{launcher_socket_outcome, watch_launcher_socket};
use crate::sources;
use crate::sources::dbus::Domain;
use crate::sources::resources;
use crate::state::{Bar, Msg};
use crate::wayland::App;
use alpheus_common::exec::{Executor, SystemExecutor};
use alpheus_common::launcher_ipc;
use alpheus_common::theme::saved::ThemeSaved;
use alpheus_common::theme::settings::{ModeSetting, ThemeSettings, ThemeSource, effective_mode, resolve_dir};
// `Scheme`: calloop's `Mode` is already in scope.
use alpheus_common::theme::{Mode as Scheme, Roles};
use alpheus_common::{paths, shutdown};
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{EventLoop, Interest, LoopHandle, Mode, PostAction, RegistrationToken, channel};
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use smithay_client_toolkit::reexports::client::globals::registry_queue_init;
use smithay_client_toolkit::reexports::client::{Connection, QueueHandle};
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

static STOP: AtomicBool = AtomicBool::new(false);
static FINISHED: AtomicBool = AtomicBool::new(false);
/// Grace period left for the loop to exit on its own after a signal.
const GRACE: Duration = Duration::from_secs(1);

/// Mail received by the loop from the other threads. One is moved once per event: the bar's
/// messages (the sound state with the open panel's headset among them) outweigh the rest.
#[allow(clippy::large_enum_variant)]
pub enum Mail {
    Bar(Msg),
    /// A finished scan: adopted by the open launcher if `generation` is its own, OR if it has no
    /// catalog of its own yet — a reopen racing a still-running scan
    /// (`scan::catalog_is_current`); otherwise it is a stale scan, from a launcher already closed
    /// or already fed, and is ignored. The generation alone is not the rule: it decides the common
    /// case only.
    Catalog {
        generation: u64,
        catalog: Catalog,
    },
    /// A finished source run, the same open's second delivery: adopted under the catalog's rule on an app launcher only.
    Entries {
        generation: u64,
        entries: Entries,
    },
    Files(u64, Vec<crate::features::launcher::files::RecentFile>), // the recent files: `host::launcher_files`
    Preview(crate::features::launcher::files::preview::Loaded),    // Quick Look's loader: `host::launcher_scan_mail`
    /// One entry's `state`, read for the open Tools menu: adopted by the open
    /// launcher with this generation only.
    ToolState {
        generation: u64,
        entry: usize,
        state: Option<bool>,
    },
    /// The states read is over: the entries it did not read (a waiting choices read stopped it), and
    /// the reader's slot is free.
    ToolStatesDone {
        generation: u64,
        unread: Vec<StateJob>,
        counts: Counts,
    },
    /// A `choices_cmd`'s lines: adopted only by the open launcher whose generation and `token` match;
    /// the reader's slot is free either way.
    ToolChoices {
        generation: u64,
        token: u64,
        entry: usize,
        lines: Vec<String>,
        failed: bool,
    },
    /// A Shield worker's report.
    Shield(crate::features::shield::ShieldMail),
    /// A capture's frame, or the worker's ending.
    Capture(crate::features::captures::app::CaptureMail),
    Wallpaper(crate::features::wallpaper::app::WallpaperMail),
    Stop,
}

/// bar.toml, read at startup, and its warnings to log, with launcher.toml's `[wallpaper]` kept for the
/// start, and bar.toml's own warning again apart (said in a bubble, `features::config_errors`).
pub fn settings(directory: &Path) -> (BarConfig, Vec<String>, WallpaperConfig, Option<String>) {
    let (mut config, warning) = BarConfig::load(&directory.join("bar.toml"));
    let (launcher, launcher_warning, _) = crate::features::launcher::config::LauncherConfig::load_over(
        &crate::features::launcher::config::config_path(directory),
        &toml::Table::new(),
    );
    let mut warnings: Vec<String> = warning.iter().cloned().chain(launcher_warning).collect();
    warnings.extend(resolve_shield(&mut config.shield, directory).into_iter().chain(std::mem::take(&mut config.notes)));
    (config, warnings, launcher.wallpaper, warning)
}

/// The `[wallpaper]` the start uses: launcher.toml's, with the saved launcher values over it when
/// there are any (the file's own warning was said by `settings`; a saved value that does not pass is
/// named by its key).
fn wallpaper_over_saved(directory: &Path, settings: &crate::features::settings::SettingsApp, plain: WallpaperConfig) -> WallpaperConfig {
    if settings.saved.launcher.is_empty() {
        return plain;
    }
    let path = crate::features::launcher::config::config_path(directory);
    let (launcher, _, stale) = crate::features::launcher::config::LauncherConfig::load_over(&path, &settings.saved.launcher);
    for s in &stale {
        log(&format!("settings: a saved setting was not applied: {}", s.key));
    }
    launcher.wallpaper
}

/// The theme: theme.toml, the mode in effect (`portal`: the portal's word in mode
/// auto, None before it answers or without one) and the colour files, through the shared resolver.
/// Startup and every reload (`App::theme_changed`) go through `resolve_dir`. Warnings: one line each.
pub fn theme(directory: &Path, saved: &ThemeSaved, portal: Option<Scheme>) -> (ThemeSettings, Roles, Vec<String>) {
    let (settings, resolved) = resolve_dir(directory, saved, || portal);
    let lines = resolved.lines();
    (settings, resolved.roles, lines)
}

/// "catppuccin, dark", "wallpaper, light (auto)": the theme in effect, for the log.
pub fn describe(settings: &ThemeSettings, mode: Scheme) -> String {
    let source = match &settings.source {
        ThemeSource::Preset(name) => *name,
        ThemeSource::Wallpaper => "wallpaper",
    };
    let mode = match mode {
        Scheme::Dark => "dark",
        Scheme::Light => "light",
    };
    let auto = if settings.mode == ModeSetting::Auto { " (auto)" } else { "" };
    format!("{source}, {mode}{auto}")
}

use crate::log::write as log;

impl App {
    /// One message from a source thread, in the order the readers need: the quick panel takes a
    /// sound message's sink list first, the OSD reads every sound message (and a passive kind's) before the
    /// bar keeps it (its trigger rules compare it with the last one), the privacy
    /// indicators read sound and compositor messages first; then the bar's own
    /// handling, and the panel refreshes if it took something.
    pub(crate) fn on_bar_message(&mut self, mut m: Msg) {
        let quick = self.quick_take(&mut m);
        if let Msg::Sound(s) = &m {
            self.osd_sound(s.as_ref());
        }
        self.osd_passive(&m);
        // Hooks first: a sound or compositor source going down must be known when the privacy
        // indicators it clears reach `hooks_capture`.
        self.hooks_msg(&m);
        self.privacy_feed(&m);
        self.battery_feed(&m);
        self.auto_feed(&m);
        self.portal_feed(&m);
        note_compositor_message(self, &m);
        // The system count was read: the user manager's again (its own link, `failed/app/mod.rs`).
        if matches!(m, Msg::UnitsRead) {
            self.failed_units_read();
        }
        let units = matches!(m, Msg::Units(_));
        on_message(self, m, || LocalTime::now().0);
        if units {
            self.failed_notice.iter_mut().for_each(crate::features::failed::Notice::settle_system);
            self.failed_deliver(false);
        }
        if quick {
            self.quick_refresh();
        }
    }
}

/// `SessionBus::session()` itself found nothing to connect to: the
/// one case that is really "no session bus".
fn no_session_bus(e: &(dyn std::error::Error + 'static)) -> String {
    format!("tray: no session bus ({})", crate::log::error_word(e))
}

/// The connection succeeded, but duplicating its fd for the event loop
/// failed: a different step than `no_session_bus`, and a line of its own, so
/// the log says which of the two failed (2026-10-06).
fn watch_fd_failed(e: &(dyn std::error::Error + 'static)) -> String {
    format!("tray: connected, but could not watch the session bus's fd ({})", crate::log::error_word(e))
}

/// Connects the tray to the session bus (blocking, once: a local socket)
/// and puts its fd in the loop — no thread. No session
/// bus: one log line, the tray stays empty, never retried.
fn start_tray(state: &mut App, handle: &LoopHandle<'static, App>) {
    let bus = match SessionBus::session() {
        Ok(b) => b,
        Err(e) => {
            log(&no_session_bus(&e));
            return;
        }
    };
    let mut tray = Tray::start(bus, PathBuf::from("/proc"));
    let fd = match tray.watch_fd() {
        Ok(fd) => fd,
        Err(e) => {
            log(&watch_fd_failed(&e));
            return;
        }
    };
    // Level-triggered: whatever libdbus has not read yet wakes the loop again.
    // Once the bus has closed (`tray_output` dropped the tray), the source
    // removes itself: a dead socket must not keep the loop spinning.
    let source = Generic::new(fd, Interest::READ, Mode::Level);
    let inserted = handle.insert_source(source, |_, _, app: &mut App| {
        app.tray_readable();
        Ok(if app.tray.conn().is_some() { PostAction::Continue } else { PostAction::Remove })
    });
    if inserted.is_err() {
        log("tray: event loop refused the session bus source");
        return;
    }
    log("tray: on the session bus");
    state.tray.connect(tray);
    // The startup calls are pending: the deadline timer is armed for them.
    state.tray_output(TrayOutput::default());
}

/// The Wayland connection closed gently (EPIPE on write, ECONNRESET on read
/// — the socket closing), rather than with a real protocol error. That is
/// what BOTH a clean end of session (log out, compositor restart — the
/// Hyprland signature changes) AND a crashing compositor
/// produce: nothing, on the client side, tells the two apart. The daemon
/// never reconnects on its own in either case (it's the session, through
/// the compositor's startup file, that relaunches it): treating them the same
/// way, as an ordinary end of session, keeps an external supervisor from
/// reading an ordinary restart or logout as a sign of failure.
///
/// `calloop` sometimes nests a source's error inside another (seen in practice: an `OtherError`
/// wrapping the original `IoError`), so the real system error is not always first in the chain. It
/// is looked for by following `source()` all the way down, not only at the top.
fn end_of_session(e: &(dyn std::error::Error + 'static)) -> bool {
    let mut current = Some(e);
    while let Some(error) = current {
        if let Some(io) = error.downcast_ref::<io::Error>()
            && matches!(io.kind(), io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset)
        {
            return true;
        }
        current = error.source();
    }
    false
}

/// How `run` ended: the exit code, or the daemon starting itself again (`stop::exec_self`, from `main`,
/// once everything `run` held is dropped).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    Exit(i32),
    Restart,
}

pub fn run() -> Ending {
    // First: a panic anywhere, any thread, logs its place, never its message (private text).
    crate::log::install_panic_hook();
    limit_malloc_arenas();
    // Block signals BEFORE any thread: all of them inherit the mask; only
    // the guard thread receives them (sigwait).
    let signals = match shutdown::block_signals() {
        Ok(s) => s,
        Err(e) => {
            log(&format!("signals: {word}", word = crate::log::error_word(&e)));
            return Ending::Exit(1);
        }
    };
    let _lock = match lock::acquire(&paths::runtime_dir().join("alpheus-demon.lock")) {
        Ok(v) => v,
        Err(m) => {
            log(&m);
            return Ending::Exit(1);
        }
    };
    // The launcher's socket, right after the lock: the lock guarantees no
    // other daemon owns it, so a leftover file is stale (Server::bind). The
    // real $XDG_RUNTIME_DIR, never a /tmp fallback (`paths::runtime_dir`).
    // Owned here (the loop only holds a Weak): dropped when `run` returns,
    // which unlinks the socket file whatever the loop's sources keep alive.
    let (launcher_server, warning) = launcher_socket_outcome(Server::bind(&launcher_ipc::socket_path(&paths::runtime_dir())));
    if let Some(w) = &warning {
        log(w);
    }
    let launcher_server: Option<Rc<Server>> = launcher_server.map(Rc::new);
    let mut loaded = load_settings();
    let plan = Plan::of(&loaded.config);
    let wallpaper = std::mem::take(&mut loaded.wallpaper);
    // `run` (blocking) is refused: see nonblocking.rs.
    let exec: Arc<dyn Executor> = Arc::new(NonBlocking(SystemExecutor::new(Duration::from_secs(2))));
    let Some((mut core, rx)) = build_app(loaded, &exec) else { return Ending::Exit(1) };
    if !insert_core_sources(&core.handle, rx, &plan) || !core.state.settings.clock.start(&core.handle, plan.seconds, clock_source) {
        log("event loop: source refused");
        return Ending::Exit(1);
    }
    start_modules(&mut core.state, &core.handle, &plan);
    start_sources(&mut core.state, &core.tx, &plan, &exec);
    // The remembered wallpaper, once the loop and its mail exist. Off: nothing read.
    core.state.wallpaper_at_start(&wallpaper, &core.qh);
    if let Some(server) = &launcher_server {
        match watch_launcher_socket(&core.handle, server, core.qh.clone()) {
            Ok(()) => log("launcher socket ready"),
            Err(e) => log(&format!("launcher socket: {word} — the bar runs without a launcher", word = crate::log::error_word(&e))),
        }
    }
    // After the socket watch: a `started` hook may call `alpheus-launch`.
    core.state.hooks_started();
    if !start_guard(signals, core.tx.clone()) {
        return Ending::Exit(1);
    }
    let (dispatch_failure, session_ended) = main_loop(&mut core.state, &mut core.event_loop, &core.qh);
    finish(core, launcher_server, dispatch_failure, session_ended)
}

/// Shuts down after the loop and says how the daemon ends. A stop asked while a restart was
/// pending wins, and so does the end of the session.
fn finish(core: Core, launcher_server: Option<Rc<Server>>, dispatch_failure: bool, session_ended: bool) -> Ending {
    let restart = core.state.settings.restart;
    let stopped = core.state.stop || STOP.load(Ordering::SeqCst) || session_ended;
    shut_down(core, launcher_server);
    ending(dispatch_failure, restart, stopped)
}

/// Caps glibc's malloc arenas before any thread starts (startup budget,
/// 15 MB): otherwise the sound and D-Bus threads would each
/// get their own arena, whose freed fragments `release_memory`
/// (`malloc_trim`) can't always hand back to the system.
///
/// It also pins the mmap threshold at glibc's own default (128 KiB). Left dynamic, glibc raises it
/// to the size of the first large block freed (a capture's 3.6 MB frame), after which such blocks
/// come from an arena's heap; on the second arena the freed block is the heap's top, which
/// `malloc_trim` never returns, so one frame's worth stayed resident after the third capture. A
/// fixed threshold keeps every block of 128 KiB or more in its own mapping, unmapped when freed.
/// See docs/decisions.md, "Large blocks are always mapped on their own".
fn limit_malloc_arenas() {
    // SAFETY: mallopt(3) only changes the allocator's configuration; no
    // other thread exists yet (sources and the guard start further below).
    #[cfg(target_env = "gnu")]
    unsafe {
        libc::mallopt(libc::M_ARENA_MAX, 2);
        libc::mallopt(libc::M_MMAP_THRESHOLD, MMAP_THRESHOLD);
    }
}

/// glibc's default mmap threshold, set explicitly so that it never moves (`limit_malloc_arenas`).
#[cfg(target_env = "gnu")]
const MMAP_THRESHOLD: libc::c_int = 128 * 1024;

/// bar.toml and the theme, read once at start-up.
struct Loaded {
    config: BarConfig,
    theme_settings: ThemeSettings,
    roles: Roles,
    theme_warnings: Vec<String>,
    /// launcher.toml's `[wallpaper]`, applied once the loop exists.
    wallpaper: WallpaperConfig,
    /// The saved settings, already laid over `config`.
    settings: crate::features::settings::SettingsApp,
    /// bar.toml's own warning, for its bubble.
    bar_warning: Option<String>,
}

/// Reads bar.toml, the saved settings over it, and the theme (warnings logged, the theme line too).
fn load_settings() -> Loaded {
    let config_dir = paths::config_dir();
    let (config, warnings, wallpaper, bar_warning) = settings(&config_dir);
    for a in &warnings {
        log(a);
    }
    let (settings, config) = crate::features::settings::SettingsApp::at_start(config, &paths::state_dir());
    let wallpaper = wallpaper_over_saved(&config_dir, &settings, wallpaper);
    // No portal yet (the portal is followed once the loop runs): mode auto starts dark.
    let (theme_settings, roles, theme_warnings) = theme(&config_dir, &settings.saved.theme, None);
    for a in &theme_warnings {
        log(a);
    }
    log(&format!("theme: {}", describe(&theme_settings, effective_mode(theme_settings.mode, None))));
    Loaded { config, theme_settings, roles, theme_warnings, wallpaper, settings, bar_warning }
}

/// What the configuration asks for, derived once before the config moves into the bar.
struct Plan {
    seconds: bool,
    want: Wanted,
    scope: Scope,
    privacy: bool,
    /// The compositor source reads the keyboard layout and mode.
    keyboard: bool,
    camera_roots: (PathBuf, PathBuf),
    resources_config: ResourcesConfig,
}

impl Plan {
    fn of(config: &BarConfig) -> Plan {
        Plan {
            seconds: clock::has_seconds(&config.clock.format) || clock::has_seconds(&config.clock.date),
            want: wanted_for(needs_of(&config.modules, &config.osd).or(config.auto.needs())),
            scope: sound_scope(&config.modules, &config.osd),
            privacy: camera_wanted(&config.modules),
            keyboard: keyboard_wanted(&config.modules, &config.osd),
            camera_roots: (config.privacy.dev_dir.clone(), config.privacy.proc_dir.clone()),
            resources_config: config.resources.clone(),
        }
    }
}

/// The daemon's live parts after `build_app`. The field order is the drop order (the loop's handle,
/// the loop, the queue handle, the connection, the sender, the app last); `shut_down` drops `state`
/// explicitly first, before the final flush.
struct Core {
    handle: LoopHandle<'static, App>,
    event_loop: EventLoop<'static, App>,
    qh: QueueHandle<App>,
    conn: Connection,
    tx: channel::Sender<Mail>,
    state: App,
}

/// Fonts, the Wayland connection, the app and its event loop, with the mail channel's two ends
/// (the receiver is returned to be inserted by `insert_core_sources`). None: the reason is logged
/// and `run` returns 1.
fn build_app(loaded: Loaded, exec: &Arc<dyn Executor>) -> Option<(Core, channel::Channel<Mail>)> {
    let Loaded { config, theme_settings, roles, theme_warnings, wallpaper: _, settings, bar_warning } = loaded;
    // cosmic-text parses fonts with rayon: one thread is enough for a bar,
    // instead of one thread per core kept around for the whole session.
    // SAFETY: no other thread exists yet (sources and the guard start after).
    unsafe { std::env::set_var("RAYON_NUM_THREADS", "1") };
    let fonts = load_fonts(&config)?;
    let conn = match Connection::connect_to_env() {
        Ok(c) => c,
        Err(e) => {
            log(&format!("no Wayland session: {word}", word = crate::log::error_word(&e)));
            return None;
        }
    };
    let (globals, file) = match registry_queue_init::<App>(&conn) {
        Ok(x) => x,
        Err(e) => {
            log(&format!("Wayland registry: {word}", word = crate::log::error_word(&e)));
            return None;
        }
    };
    let qh = file.handle();
    // The bar's tints and shape follow `module_colors` and `style` from its first paint (`Bar::new`
    // starts at none and flat).
    let mut bar = Bar::new(config);
    bar.module_colors = theme_settings.module_colors;
    bar.style = theme_settings.style;
    let mut state = match App::new(&globals, &qh, bar, theme_settings, roles, fonts, exec.clone()) {
        Ok(e) => e,
        Err(m) => {
            log(&m);
            return None;
        }
    };
    (state.theme.warnings, state.settings) = (theme_warnings, settings);
    state.config_errors = crate::features::config_errors::ConfigErrorsApp::new(bar_warning);
    let event_loop: EventLoop<'static, App> = match EventLoop::try_new() {
        Ok(b) => b,
        Err(e) => {
            log(&format!("event loop: {word}", word = crate::log::error_word(&e)));
            return None;
        }
    };
    let handle = event_loop.handle();
    state.loop_handle = Some(handle.clone());
    state.displays_sync();
    crate::features::clipboard::start_line(state.clipboard.as_ref(), state.bar.config.clipboard.enabled);
    state.clipboard_attach_at_start();
    if WaylandSource::new(conn.clone(), file).insert(handle.clone()).is_err() {
        log("Wayland source: could not insert");
        return None;
    }
    let (tx, rx) = channel::channel::<Mail>();
    state.mail = Some(tx.clone());
    Some((Core { handle, event_loop, qh, conn, tx, state }, rx))
}

/// The bar's fonts, a warning logged; None (logged) when none can be loaded.
fn load_fonts(config: &BarConfig) -> Option<Fonts> {
    let (fonts, warning) = Fonts::load(&config.font, config.height).inspect_err(|m| log(m)).ok()?;
    warning.inspect(|a| log(a));
    Some(fonts)
}

/// The clock's source: one wakeup per display change (a minute, or a second if the format shows
/// one), never more. It fires at once; `SettingsApp::clock` holds it and arms it again when a
/// format changes the period.
pub(crate) fn clock_source(handle: &LoopHandle<'static, App>, seconds: bool) -> Option<RegistrationToken> {
    let timer = Timer::immediate();
    handle
        .insert_source(timer, move |_, _, state: &mut App| {
            let (h, nanos) = LocalTime::now();
            on_message(state, Msg::Clock(h), || h); // never consulted: Msg::Clock is not "from the compositor"
            state.dnd_check_clock(); // a timed do-not-disturb's end, by the wall clock (suspend)
            state.timer_check_clock(); // the focus timer's end, likewise
            crate::features::auto::night_tick(state); // the night light's colour, caught up after a sleep
            TimeoutAction::ToDuration(clock::next_tick(h.second, nanos, seconds))
        })
        .ok()
}

/// The loop's own sources: the mail channel and the resources timer when shown (the clock is armed
/// by `run`, in `SettingsApp::clock`). False: one was refused (logged).
fn insert_core_sources(handle: &LoopHandle<'static, App>, rx: channel::Channel<Mail>, plan: &Plan) -> bool {
    // Each callback (channel, clock) only raises the `dirty` flag (see `DeferredRedraw`): neither one draws. A burst of several
    // messages (e.g. niri, which sends several at once) handled in the same `dispatch()` pass thus redraws only once, after the
    // `while` loop, instead of once per message. A `Msg::Compositor` among them also raises `WindowsFeed`'s flag, fed to an open
    // launcher at most once the same way (`after_dispatch_windows`, below the loop).
    let mail = handle.insert_source(rx, |ev, _, state: &mut App| match ev {
        channel::Event::Msg(Mail::Bar(m)) => state.on_bar_message(m),
        channel::Event::Msg(m @ (Mail::Catalog { .. } | Mail::Files(..) | Mail::Entries { .. } | Mail::Preview(..))) => {
            launcher_scan_mail(state, m);
        }
        // The Tools menu's reader (features/tools/app/mod.rs): one entry's state, the end of a states read, a choices read.
        channel::Event::Msg(Mail::ToolState { generation, entry, state: read }) => state.tools_state(generation, entry, read),
        channel::Event::Msg(Mail::ToolStatesDone { generation, unread, counts }) => state.tools_states_done(generation, unread, counts),
        channel::Event::Msg(Mail::ToolChoices { generation, token, entry, lines, failed }) => {
            state.tools_choices(generation, token, entry, lines, failed);
        }
        channel::Event::Msg(Mail::Shield(m)) => state.shield_mail(m),
        channel::Event::Msg(Mail::Capture(m)) => state.capture_mail(m),
        channel::Event::Msg(Mail::Wallpaper(m)) => state.wallpaper_mail(m),
        channel::Event::Msg(Mail::Stop) | channel::Event::Closed => state.stop = true,
    });
    if mail.is_err() {
        log("event loop: source refused");
        return false;
    }
    // Resources: a reading of /proc every `interval` seconds, on the loop
    // (a few µs), only if the module is shown.
    if plan.want.resources {
        let mut reader = resources::Reader::new(
            resources::Roots {
                root: "/".into(),
                home: std::env::var_os("HOME").filter(|h| !h.is_empty()).map(PathBuf::from),
                statfs: crate::sys::statvfs,
            },
            &plan.resources_config,
        );
        let period = resources_period(&plan.resources_config);
        let r = handle.insert_source(Timer::immediate(), move |_, _, state: &mut App| {
            // A change of `show` or `disk_mounts` from the control center: the reader is rebuilt on this timer.
            if let Some(config) = state.settings.reader.take() {
                reader.reconfigure(&config);
            }
            state.resources_tick(reader.sample());
            TimeoutAction::ToDuration(period)
        });
        if r.is_err() {
            log("event loop: resources timer refused");
            return false;
        }
    }
    true
}

/// The modules that live on the loop: the theme watch, the camera watch, the tray, media,
/// notifications, the mode file and the portal; the theme is resolved once more last. The order
/// matters (see the comments, and the guardrail on the startup theme).
fn start_modules(state: &mut App, handle: &LoopHandle<'static, App>, plan: &Plan) {
    let want = &plan.want;
    // Hot reload of the theme: one inotify fd, no thread, no timer.
    crate::watch::start(state, handle);
    // The camera devices: an inotify fd and one scan, only with `privacy`.
    if plan.privacy {
        crate::features::privacy::camera_app::start(state, handle, &plan.camera_roots.0, &plan.camera_roots.1);
    }
    if want.tray {
        start_tray(state, handle);
    }
    // The media module: on the tray's connection, or on the bar's link, which the portal joins next.
    state.start_media(want.media);
    // The user manager's failed-units count, on the same connection.
    if want.failed && state.bar.config.failed.user_units {
        state.start_failed(true);
    } else {
        state.failed_user_never();
    }
    // The notifications server: do-not-disturb as it was left, then the name requested on the
    // tray's connection or on the bar's link (shared with the media module and the portal).
    if want.notifications {
        state.dnd_load(alpheus_common::local_time::unix_secs());
    }
    // The focus timer as it was left (nothing without `timer` in `modules`): its chip, even idle,
    // and its deadline; with the loop handle made, whatever `notifications` is.
    state.timer_load(crate::features::timer::app::unix_ms());
    state.start_notifications(want.notifications);
    // A capture's or a voice private file left by a daemon that was killed mid-copy or mid-dictation.
    _ = [crate::features::captures::deliver::remove_stale, crate::features::voice::remove_stale]
        .map(|f| f(&paths::runtime_dir().join("alpheus")));
    // The mode file for the TUI: $XDG_RUNTIME_DIR/alpheus/mode, nothing when unset.
    state.theme.mode_runtime = alpheus_common::theme::mode_file::runtime_from(|k| std::env::var_os(k));
    // mode = "auto": the portal on the tray's connection, or on the bar's link (shared with the media
    // module) when the tray is off. Never a second connection, never a retry.
    state.follow_portal_if_auto();
    // Written now, once the mode is known: dark until the portal answers (then rewritten).
    state.publish_mode();
    // One more resolve, last: a file matugen wrote between the first read and the watch being
    // armed (or half-written at the first read) is picked up now, and from here on the watch sees
    // everything. After `start_tray` and `follow_portal_if_auto`, never before: earlier, the
    // portal start would see no bus and give up for the whole session. Idempotent: no repaint when
    // the roles are equal, warnings deduplicated.
    state.theme_changed();
}

/// The threads that feed the loop: compositor, sound and D-Bus, each only when wanted.
fn start_sources(state: &mut App, tx: &channel::Sender<Mail>, plan: &Plan, exec: &Arc<dyn Executor>) {
    let want = &plan.want;
    let tx_compositor = tx.clone();
    sources::start(sources::detect(|k| std::env::var_os(k)), plan.keyboard, move |e| {
        tx_compositor.send(Mail::Bar(Msg::Compositor(e))).is_ok()
    });
    if want.sound {
        let tx = tx.clone();
        // Shared with the quick panel: the loop keeps a clone (`App::quick.sound_tap`).
        let tap = Arc::new(crate::pipewire::SoundTap::new(plan.privacy));
        state.quick.sound_tap = Some(tap.clone());
        sources::sound::start(exec.clone(), plan.scope, tap, move |s| tx.send(Mail::Bar(Msg::Sound(s))).is_ok());
    }
    if !want.dbus.is_empty() {
        let tx = tx.clone();
        // The quick panel's Wi-Fi: the loop asks the D-Bus thread through this tap, two fds at rest, no thread, no timer (the panel and the network domain only).
        if state.quick_enabled() && want.dbus.contains(&Domain::Network) {
            match sources::dbus::wifi::WifiTap::new() {
                Ok(t) => state.quick.wifi_tap = Some(Arc::new(t)),
                Err(e) => log(&format!("quick: no Wi-Fi tap ({word})", word = crate::log::error_word(&e))),
            }
            // The VPN row and detail: read on the network domain, with the Wi-Fi's.
            match sources::dbus::vpn::VpnTap::new() {
                Ok(t) => state.quick.vpn_tap = Some(Arc::new(t)),
                Err(e) => log(&format!("quick: no VPN tap ({word})", word = crate::log::error_word(&e))),
            }
        }
        // The Bluetooth row and detail, the same way as the Wi-Fi tap above.
        if state.quick_enabled() && want.dbus.contains(&Domain::Bluetooth) {
            match sources::dbus::bt::BtTap::new() {
                Ok(t) => state.quick.bt_tap = Some(Arc::new(t)),
                Err(e) => log(&format!("quick: no Bluetooth tap ({word})", word = crate::log::error_word(&e))),
            }
        }
        // The battery detail's button: the keeper's tap, only with `charge_limit = true` and the panel.
        state.battery.make_tap(state.bar.config.battery.charge_limit, state.quick_enabled());
        // The failed-units count's word (`failed-refresh`), only with its domain.
        if want.dbus.contains(&Domain::Units) {
            match sources::dbus::UnitsTap::new() {
                Ok(t) => state.units_tap = Some(Arc::new(t)),
                Err(e) => log(&format!("failed: no units tap ({word})", word = crate::log::error_word(&e))),
            }
        }
        let tx_read = tx.clone();
        sources::dbus::start(
            want.dbus.clone(),
            state.quick.wifi_tap.clone(),
            state.quick.bt_tap.clone(),
            state.quick.vpn_tap.clone(),
            state.units_tap.clone(),
            sources::dbus::SessionOptions::of(&state.bar.config),
            state.bar.config.battery.charge_limit,
            state.battery.tap(),
            move |s| sources::dbus::messages(s).into_iter().all(|m| tx.send(Mail::Bar(m)).is_ok()),
            move || tx_read.send(Mail::Bar(Msg::UnitsRead)).is_ok(),
        );
    }
}

/// Guard thread: waits for a signal without running, asks the loop to
/// stop, forces an exit if it doesn't finish within the grace period.
/// False: it could not start (logged).
fn start_guard(signals: libc::sigset_t, tx: channel::Sender<Mail>) -> bool {
    let guard = std::thread::Builder::new().name("guard".into()).spawn(move || {
        let sig = shutdown::wait_signal(&signals);
        STOP.store(true, Ordering::SeqCst);
        let _ = tx.send(Mail::Stop);
        let grace = shutdown_grace(crate::features::captures::record::LIVE.load(Ordering::SeqCst));
        shutdown::watch(&STOP, &FINISHED, grace, Duration::from_millis(20), || std::process::exit(128 + sig));
    });
    if guard.is_err() {
        log("guard thread failed");
        return false;
    }
    true
}

/// Whether the loop goes on: no stop was asked and no change asked the daemon to start again.
fn keeps_running(stop: bool, settings: &crate::features::settings::SettingsApp) -> bool {
    !stop && !settings.restart
}

/// How `run` ends: a failed loop is an exit code for the supervisor, a requested restart is the
/// daemon starting itself again, unless a stop was asked or the session ended meanwhile.
fn ending(dispatch_failure: bool, restart: bool, stopped: bool) -> Ending {
    if restart && !dispatch_failure && !stopped { Ending::Restart } else { Ending::Exit(exit_code(dispatch_failure)) }
}

/// Dispatches until a stop or a restart is asked, or the loop fails: whether it failed, and whether
/// the session ended.
fn main_loop(state: &mut App, event_loop: &mut EventLoop<'static, App>, qh: &QueueHandle<App>) -> (bool, bool) {
    let mut dispatch_failure = false;
    let mut session_ended = false;
    while keeps_running(state.stop, &state.settings) {
        if let Err(e) = event_loop.dispatch(None, state) {
            if end_of_session(&e) {
                log(&format!("end of session: {word}", word = crate::log::error_word(&e)));
                session_ended = true;
            } else {
                log(&format!("loop: {word}", word = crate::log::error_word(&e)));
                dispatch_failure = true;
            }
            break;
        }
        after_dispatch(state);
        after_dispatch_windows(state);
        // The deferred draws first: a draw that panics has its fail path seen by this pass's keyboard request.
        // A launcher draw that found both buffers busy, done now if one was released.
        state.launcher_guarded("deferred draw", |app| {
            if app.launcher.as_ref().is_some_and(|o| o.redraw_due()) {
                app.launcher_redraw();
            }
        });
        state.notes_guarded("deferred draw", |app| app.notes.after_dispatch(&mut app.fonts, &app.roles, app.bar.config.height));
        state.select_guarded("deferred draw", |app| app.select.after_dispatch(&mut app.fonts, &app.roles, app.bar.config.height));
        state.pick_guarded("deferred draw", |app| app.pick_after_dispatch());
        // The asks of the pass, the keyboard's request, the paint; then the answers owners read themselves.
        drop(crate::shell::host::settle(state, App::route_answers));
        // Outside the dispatch: a released keyboard's last reference (`retired`).
        state.popup.drain_retired();
        // After the whole batch (so any `output_destroyed` paired with a
        // `closed` of this same batch has already run): places the bar
        // back on outputs `closed` marked for restoration and that are
        // still known now (see `App::restore_pending`'s doc).
        state.restore_pending(qh);
    }
    (dispatch_failure, session_ended)
}

mod feed;
mod shield;
mod stop;
pub use stop::exec_self;
use stop::{exit_code, shut_down, shutdown_grace};
mod wanted;
pub use feed::*;
pub(crate) use shield::resolve_shield;
pub use wanted::*;
#[cfg(test)]
mod tests;
