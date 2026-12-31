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

use super::feed::on_message;
use super::mail::Mail;
use super::shield::resolve_shield;
use super::wanted::{Wanted, resources_period};
use crate::features::launcher::launcher_scan_mail;
use crate::lock;
use crate::shell::overlay::CloseReason;
use crate::shell::socket::glue::{launcher_socket_outcome, watch_launcher_socket};
use crate::shell::socket::server::Server;
use crate::wayland::App;
use alpheus_bar::state::msg::Msg;
use alpheus_base::log::write as log;
use alpheus_base::sys::clock::{self, LocalTime};
use alpheus_base::sys::nonblocking::NonBlocking;
use alpheus_common::exec::executor::Executor;
use alpheus_common::exec::system::SystemExecutor;
use alpheus_common::theme::roles::Roles;
use alpheus_common::theme::settings::theme_settings::ThemeSettings;
use alpheus_common::{paths, process::shutdown};
use alpheus_config::wallpaper::WallpaperConfig;
use alpheus_config::{bar::bar_config::BarConfig, modules::resources::ResourcesConfig};
use alpheus_ipc::launcher_ipc;
use alpheus_sources::resources::reader;
use alpheus_sources::resources::reader::roots::Roots;
use alpheus_sources::sound::pipewire::scope::Scope;
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{EventLoop, LoopHandle, RegistrationToken, channel};
use smithay_client_toolkit::reexports::client::{Connection, QueueHandle};
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use build::build_app;
use pass::{ending, main_loop};
use read::load_settings;
use start::{start_modules, start_sources};
use stop::{exit_code, shut_down, shutdown_grace};

mod build;
mod pass;
pub mod read;
mod start;
pub mod stop;

static STOP: AtomicBool = AtomicBool::new(false);
static FINISHED: AtomicBool = AtomicBool::new(false);
/// Grace period left for the loop to exit on its own after a signal.
const GRACE: Duration = Duration::from_secs(1);

/// glibc's default mmap threshold, set explicitly so that it never moves (`limit_malloc_arenas`).
#[cfg(target_env = "gnu")]
const MMAP_THRESHOLD: libc::c_int = 128 * 1024;

/// How `run` ended: the exit code, or the daemon starting itself again (`stop::exec_self`, from `main`,
/// once everything `run` held is dropped).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    Exit(i32),
    Restart,
}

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

/// bar.toml, read at startup, and its warnings to log, with launcher.toml's `[wallpaper]` kept for the
/// start, and bar.toml's own warning again apart (said in a bubble, `features::config_errors`).
pub fn settings(directory: &Path) -> (BarConfig, Vec<String>, WallpaperConfig, Option<String>) {
    let (mut config, warning) = BarConfig::load(&directory.join("bar.toml"));
    let (launcher, launcher_warning, _) = alpheus_config::launcher::launcher_config::LauncherConfig::load_over(
        &alpheus_config::launcher::launcher_config::config_path(directory),
        &toml::Table::new(),
    );
    let mut warnings: Vec<String> = warning.iter().cloned().chain(launcher_warning).collect();
    warnings.extend(resolve_shield(&mut config.shield, directory).into_iter().chain(std::mem::take(&mut config.notes)));
    (config, warnings, launcher.wallpaper, warning)
}

pub fn run() -> Ending {
    // First: a panic anywhere, any thread, logs its place, never its message (private text).
    alpheus_base::log::install_panic_hook();
    limit_malloc_arenas();
    // Block signals BEFORE any thread: all of them inherit the mask; only
    // the guard thread receives them (sigwait).
    let signals = match shutdown::block_signals() {
        Ok(s) => s,
        Err(e) => {
            log(&format!("signals: {word}", word = alpheus_base::log::error_word(&e)));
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
    let (launcher_server, warning) = launcher_socket_outcome(Server::bind(&launcher_ipc::socket::socket_path(&paths::runtime_dir())));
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
            Err(e) => log(&format!("launcher socket: {word} — the bar runs without a launcher", word = alpheus_base::log::error_word(&e))),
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

/// The clock's source: one wakeup per display change (a minute, or a second if the format shows
/// one), never more. It fires at once; `SettingsApp::clock` holds it and arms it again when a
/// format changes the period.
pub(crate) fn clock_source(handle: &LoopHandle<'static, App>, seconds: bool) -> Option<RegistrationToken> {
    let timer = Timer::immediate();
    handle
        .insert_source(timer, move |_, (), state: &mut App| {
            let (h, nanos) = LocalTime::now();
            on_message(state, Msg::Clock(h), || h); // never consulted: Msg::Clock is not "from the compositor"
            // A timed do-not-disturb's end, by the wall clock (suspend).
            let unix_secs = alpheus_common::local_time::unix_secs();
            let out = state.dnd.check_clock(crate::features::dnd::sharing_enabled(&state.bar.config), unix_secs);
            state.map_dnd(out);
            let cal_out = state.calendar.tick(&h, unix_secs as i64);
            state.popup.calendar_out(cal_out);
            state.timer_check_clock(); // the focus timer's end, likewise
            crate::features::auto::night_tick(state); // the night light's colour, caught up after a sleep
            TimeoutAction::ToDuration(clock::next_tick(h.second, nanos, seconds))
        })
        .ok()
}

/// The loop's own sources: the mail channel and the resources timer when shown (the clock is armed
/// by `run`, in `SettingsApp::clock`). False: one was refused (logged).
fn insert_core_sources(handle: &LoopHandle<'static, App>, rx: channel::Channel<Mail>, plan: &Plan) -> bool {
    use crate::shell::guard::guarded;
    // Each callback (channel, clock) only raises the `dirty` flag (see `DeferredRedraw`): neither one draws. A burst of several
    // messages (e.g. niri, which sends several at once) handled in the same `dispatch()` pass thus redraws only once, after the
    // `while` loop, instead of once per message. A `Msg::Compositor` among them also raises `WindowsFeed`'s flag, fed to an open
    // launcher at most once the same way (`after_dispatch_windows`, below the loop).
    let mail = handle.insert_source(rx, |ev, (), state: &mut App| match ev {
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
        channel::Event::Msg(Mail::Shield(m)) => {
            let (watched, quick) = (state.theme.watch.as_ref().is_some_and(|w| w.shield_armed()), state.popup.quick().is_some());
            let Some(out) = state.shield.as_mut().map(|s| s.mail(m, watched, quick, std::time::Instant::now())) else { return };
            state.map_shield(out);
        }
        channel::Event::Msg(Mail::Capture(m)) => state.capture_mail(m),
        channel::Event::Msg(Mail::Wallpaper(m)) => {
            let Some(out) = guarded("mail", || state.wallpaper.mail(m, &state.shm, state.exec.as_ref())) else { return };
            state.map_wallpaper(out);
        }
        channel::Event::Msg(Mail::Stop) | channel::Event::Closed => state.stop = true,
    });
    if mail.is_err() {
        log("event loop: source refused");
        return false;
    }
    // Resources: a reading of /proc every `interval` seconds, on the loop
    // (a few µs), only if the module is shown.
    if plan.want.resources {
        let mut reader = reader::Reader::new(
            Roots {
                root: "/".into(),
                home: std::env::var_os("HOME").filter(|h| !h.is_empty()).map(PathBuf::from),
                statfs: alpheus_base::sys::calls::statvfs,
            },
            &plan.resources_config,
        );
        let period = resources_period(&plan.resources_config);
        let r = handle.insert_source(Timer::immediate(), move |_, (), state: &mut App| {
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

/// Guard thread: waits for a signal without running, asks the loop to
/// stop, forces an exit if it doesn't finish within the grace period.
/// False: it could not start (logged).
fn start_guard(signals: libc::sigset_t, tx: channel::Sender<Mail>) -> bool {
    let guard = std::thread::Builder::new().name("guard".into()).spawn(move || {
        let sig = shutdown::wait_signal(&signals);
        STOP.store(true, Ordering::SeqCst);
        let _ = tx.send(Mail::Stop);
        let grace = shutdown_grace(alpheus_captures::output::record::LIVE.load(Ordering::SeqCst));
        shutdown::watch(&STOP, &FINISHED, grace, Duration::from_millis(20), || std::process::exit(128 + sig));
    });
    if guard.is_err() {
        log("guard thread failed");
        return false;
    }
    true
}

#[cfg(test)]
mod tests;
