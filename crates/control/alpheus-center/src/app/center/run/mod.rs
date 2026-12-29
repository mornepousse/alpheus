//! The real program: the terminal, the worker thread, the event loop and the external tools.
//!
//! `run` reads the options and the config files (`build_app`), starts the worker (`worker::spawn_with`)
//! and a guard thread, then runs `event_loop`: each turn it sends the requests the `App` queued,
//! draws, opens an external tool if one is asked for, waits up to 100 ms for a key or mouse event,
//! hands over the worker's answers and calls `App::on_tick`. The loop itself has no unit test
//! (`tests/first_render.rs` covers the first render, and a real run covers the rest); its exit
//! decision, `parse_options` and what closing does with a display trial are tested.
//!
//! Never:
//! - decide anything about a tab: every decision is in `App`; this file only moves things between
//!   the `App`, the worker, the terminal and the tools;
//! - leave the terminal broken or a tool running: `Cleanup` restores the one and kills the other
//!   on every way out, and the guard thread ends the process after a stop signal if the loop is
//!   stuck.
//!
//! See: docs/features/control-center.md,
//! docs/decisions.md ("The control center runs a fixed list of commands, and systemctl only to read, or to restart or clear a user unit").

use super::App;
use crate::app::center::run::flow::event_loop;
use crate::app::center::run::options::Options;
use crate::app::center::tabs::diagnostics::diag_item::DiagItem;
use crate::backends::displays::Displays;
use crate::backends::set::Backends;
use crate::config::Config;
use crate::exec::system::SystemExecutor;
use crate::input::keymap::Keymap;
use crate::look::theme::Theme;
use crate::run::tools::newt;
use crate::run::tools::process_launcher::ProcessLauncher;
use crate::run::worker;
use crate::run::worker::domain::Domain;
use crate::run::worker::request::Request;
use crate::run::worker::update::Update;
use crate::state::tab::Tab;
use alpheus_common::exec::path_dirs::path_dirs;
pub use alpheus_common::paths::{config_dir, runtime_dir};
use alpheus_common::process::shutdown::{STOP_REQUESTED, block, wait_signal, watch};
use alpheus_common::theme::saved::ThemeSaved;
use alpheus_ipc::backends::power::session_commands::SessionCommands;
use alpheus_ipc::center_control;
use alpheus_ipc::diagnostics::query::preset::Preset;
use alpheus_ipc::displays::profiles;
use alpheus_ipc::radios::wifi_qr::wifi_qr_program;
use ratatui::crossterm::event::{DisableFocusChange, DisableMouseCapture, EnableFocusChange, EnableMouseCapture};
use ratatui::crossterm::execute;
use std::io;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub mod control;
pub mod flow;
pub mod foreground;
pub mod front;
pub mod managed;
pub mod options;
mod terminal;
mod updates;

/// Maximum time a system command gets before being killed.
pub const TOOL_TIMEOUT: Duration = Duration::from_secs(2);

/// Raised once `run` is done, cleanup included.
static LOOP_DONE: AtomicBool = AtomicBool::new(false);
/// Time left for the loop to exit on its own after a signal.
const GRACE: Duration = Duration::from_millis(300);

/// How long closing waits for a displays action still in the worker (a Keep pressed just before
/// quitting, a try not answered yet) before deciding on the revert.
pub const CLOSE_WAIT: Duration = Duration::from_secs(2);

/// Cleanup guard: as long as it's alive, its destruction (normal return of
/// `run`, an early `?` such as `EnableMouseCapture`'s, or a panic unwinding
/// the stack) restores the terminal and kills any tool still running.
/// `Drop` runs in every one of these cases, unlike code placed after an exit
/// point, which a `?` or a panic can skip.
struct Cleanup {
    exec: Arc<SystemExecutor>,
}

/// Closing with a display trial waiting for Keep: the daemon is asked to revert it now. Best
/// effort, nothing reported: the daemon's own 15 s deadline is the safety net (a closed window, a
/// killed alpheus).
fn revert_on_close(app: &App, displays: &dyn Displays) {
    if app.trial_open() {
        let _ = displays.revert();
    }
}

/// Closing: what the app queued goes to the worker; a displays action still in flight is waited
/// for, at most `wait`, so a Keep reaches the daemon and a try is not overtaken by the revert;
/// then a trial still open is reverted.
pub fn close(app: &mut App, tx: &Sender<Request>, rx: &Receiver<Update>, displays: &dyn Displays, wait: Duration) {
    for r in app.take_requests() {
        let _ = tx.send(r);
    }
    let deadline = Instant::now() + wait;
    while app.is_pending(Domain::Displays) {
        let Some(left) = deadline.checked_duration_since(Instant::now()) else { break };
        match rx.recv_timeout(left) {
            Ok(u) => app.on_update(u, Instant::now()),
            Err(_) => break, // out of time, or the worker gone
        }
    }
    revert_on_close(app, displays);
}

/// Blocks the signals the guard waits for, in this thread and those it spawns afterwards. SIGINT
/// is not one: `ProcessLauncher` handles it while a tool has the window.
fn block_guarded() -> io::Result<libc::sigset_t> {
    block(&[libc::SIGTERM, libc::SIGHUP])
}

/// The guard thread's whole life: asleep until a stop signal, it asks the loop to stop and calls
/// `force` if the loop has not ended within the grace period. Window closed (SIGHUP): crossterm
/// can spin forever in `event::poll` on the hung-up terminal (read → 0/EIO, retried in a loop) and
/// the loop never sees the flag again, so this thread does not depend on crossterm.
fn guard(signals: &libc::sigset_t, stop: &AtomicBool, done: &AtomicBool, force: impl FnOnce(libc::c_int)) {
    let sig = wait_signal(signals);
    stop.store(true, Ordering::SeqCst);
    watch(stop, done, GRACE, Duration::from_millis(50), || force(sig));
}

/// Starts the guard thread. A forced exit kills the tools in progress first, then calls `exit`.
fn spawn_guard(signals: libc::sigset_t, exec: Arc<SystemExecutor>, exit: impl FnOnce(i32) + Send + 'static) -> JoinHandle<()> {
    std::thread::spawn(move || {
        guard(&signals, &STOP_REQUESTED, &LOOP_DONE, |sig| {
            exec.kill_running(); // no tool left behind
            exit(128 + sig);
        });
    })
}

/// Should the loop stop? ("q" or a stop signal received.)
pub fn should_exit(app: &App, done: &AtomicBool) -> bool {
    app.should_quit || done.load(Ordering::SeqCst)
}

/// Opens the Diag tab's journal on `preset`, as Enter on its chip does.
pub fn open_preset(app: &mut App, preset: Preset) {
    app.diag_activate(DiagItem::Preset(preset));
}

/// Builds the `App` from the files in `dir`: config.toml, the theme, the keys and displays.toml. A
/// file that cannot be read or is invalid gives its default and a startup warning, never an error.
pub fn build_app(dir: &Path, tab: Tab, now: Instant) -> App {
    build_app_in(dir, &alpheus_common::paths::state_dir(), tab, now)
}

/// `build_app` with the state directory given: the settings file's saved theme keys come from it.
pub fn build_app_in(dir: &Path, state: &Path, tab: Tab, now: Instant) -> App {
    let (config, w_config) = Config::load(&dir.join("config.toml"));
    // The mode the daemon publishes (read from `$XDG_RUNTIME_DIR/alpheus/mode`), read only in mode auto; no D-Bus here.
    let runtime = alpheus_common::theme::mode_file::runtime_from(|k| std::env::var_os(k));
    let (theme, w_theme) = Theme::load(dir, runtime.as_deref(), &ThemeSaved::read(state));
    let (keymap, w_keys) = match Keymap::from_config(&config.keys) {
        Ok(k) => (k, None),
        Err(e) => (Keymap::default(), Some(format!("keys: {e}"))),
    };
    let (session, w_session) = SessionCommands::load(&dir.join("bar.toml"));
    let displays_toml = dir.join("displays.toml");
    let (display_profiles, w_displays) = profiles::load(&displays_toml);
    let mut app = App::with_session(config, theme, keymap, session, tab, now);
    app.displays.profiles = display_profiles;
    app.displays.profiles_path = Some(displays_toml);
    // Unreadable or invalid file: saving would overwrite it without having
    // read it, so saving is refused until the file has been fixed.
    app.displays.profiles_invalid = w_displays.is_some();
    app.appearance.dir = Some(dir.to_path_buf());
    app.appearance.state = Some(state.to_path_buf());
    app.appearance.runtime = runtime;
    if app.tab == Tab::Appearance {
        app.appearance_open();
    }
    for w in [w_config, w_keys, w_displays, w_session].into_iter().flatten().chain(w_theme) {
        app.warn(w);
    }
    app
}

impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), DisableFocusChange, DisableMouseCapture);
        ratatui::restore();
        self.exec.kill_running();
    }
}

/// The tool backends, the session actions running the app's own `[quick]` commands: the Power tab
/// shows the buttons of `app.session`, so what a button runs must come from the same value.
pub fn backends_for(
    app: &App,
    exec: Arc<dyn crate::exec::executor::Executor>,
    runtime_dir: std::path::PathBuf,
    env: worker::env::Env,
) -> Backends {
    Backends::system(exec, runtime_dir, app.session.clone(), env)
}

/// What the worker's health checks read from the environment: the process's own. The one place
/// besides `build_app` that reads it (the guardrail counts the reads).
pub fn process_env() -> worker::env::Env {
    Arc::new(|k| std::env::var_os(k))
}

/// The launcher for a tool, with the newt palette decided once from `env` (the environment
/// `process_env` reads, so `run/tools` reads none).
fn launcher(env: &worker::env::Env) -> ProcessLauncher {
    ProcessLauncher::new(newt::newt_colors(|k| env(k)))
}

/// The Wi-Fi QR program of the Network tab's Share row: on the `$PATH` of `env`, else beside `exe`.
fn wifi_share_program(env: &worker::env::Env, exe: &Path) -> Option<std::path::PathBuf> {
    wifi_qr_program(&path_dirs(|k| env(k)), exe, Path::is_file)
}

/// Runs the control center until the user quits or a stop signal arrives.
pub fn run(options: Options) -> io::Result<()> {
    // Before any thread: the worker inherits the mask.
    let signals = block_guarded()?;
    let mut app = build_app(&config_dir(), options.tab, Instant::now());
    app.wifi_share = wifi_share_program(&process_env(), &std::env::current_exe().unwrap_or_default());
    if let Some(page) = options.page {
        app.open_settings_page(page);
    }
    if let Some(preset) = options.preset {
        open_preset(&mut app, preset);
    }
    let exec = Arc::new(SystemExecutor::new(TOOL_TIMEOUT));
    let backends = backends_for(&app, exec.clone(), runtime_dir(), process_env());
    let displays = backends.displays.clone();
    let (tx, rx) = worker::spawn_with(backends, process_env());
    spawn_guard(signals, exec.clone(), |code| std::process::exit(code));
    let r = {
        // Also installs terminal restoration on panic; panics itself as `ratatui::init` does.
        let mut terminal = terminal::init().expect("failed to initialize terminal");
        let _cleanup = Cleanup { exec };
        // A socket that cannot be bound leaves a window that works and is never asked anything.
        let control = options.managed.as_deref().and_then(|t| control::Control::bind(&center_control::token::dir(), t).ok());
        execute!(io::stdout(), EnableMouseCapture, EnableFocusChange)
            .and_then(|()| event_loop(&mut terminal, app, options.tool, control, &tx, &rx, &*displays))
    }; // Cleanup runs here
    LOOP_DONE.store(true, Ordering::SeqCst);
    r
}

#[cfg(test)]
mod tests;
