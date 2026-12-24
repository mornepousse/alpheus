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
use crate::app::center::tabs::diagnostics::DiagItem;
use crate::backends::set::Backends;
use crate::backends::{Displays, SessionCommands};
use crate::config::center::Config;
use crate::diagnostics::query::preset::Preset;
use crate::displays::profiles;
use crate::exec::SystemExecutor;
use crate::input::keymap::Keymap;
use crate::look::theme::Theme;
use crate::run::tools::newt;
use crate::run::tools::process_launcher::ProcessLauncher;
use crate::run::worker;
use crate::run::worker::domain::Domain;
use crate::run::worker::request::Request;
use crate::run::worker::update::Update;
use crate::state::intent::external::External;
use crate::state::tab::Tab;
use crate::ui;
use alpheus_common::center_control;
pub use alpheus_common::paths::{config_dir, runtime_dir};
use alpheus_common::process::shutdown::{SIGNAL_RECEIVED, STOP_REQUESTED, install_signals, watch};
use alpheus_common::settings::keys::page::Page;
use alpheus_common::theme::saved::ThemeSaved;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{DisableFocusChange, DisableMouseCapture, EnableFocusChange, EnableMouseCapture};
use ratatui::crossterm::execute;
use std::io;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};
use terminal::TerminalFront;

pub mod foreground;
pub mod managed;
mod terminal;
mod updates;

/// Maximum time a system command gets before being killed.
pub const TOOL_TIMEOUT: Duration = Duration::from_secs(2);

/// Raised once `run` is done, cleanup included.
static LOOP_DONE: AtomicBool = AtomicBool::new(false);
/// Time left for the loop to exit on its own after a signal.
const GRACE: Duration = Duration::from_millis(300);

/// Closing with a display trial waiting for Keep: the daemon is asked to revert it now. Best
/// effort, nothing reported: the daemon's own 15 s deadline is the safety net (a closed window, a
/// killed alpheus).
fn revert_on_close(app: &App, displays: &dyn Displays) {
    if app.trial_open() {
        let _ = displays.revert();
    }
}

/// How long closing waits for a displays action still in the worker (a Keep pressed just before
/// quitting, a try not answered yet) before deciding on the revert.
pub const CLOSE_WAIT: Duration = Duration::from_secs(2);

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

/// Starts the guard thread. Window closed (SIGHUP): crossterm can spin
/// forever in `event::poll` on the hung-up terminal (read → 0/EIO, retried
/// in a loop): the loop never sees the flag again. The guard thread does
/// not depend on crossterm: once the grace period has passed, it kills the
/// tools in progress and ends the process.
fn spawn_guard(exec: Arc<SystemExecutor>) {
    std::thread::spawn(move || {
        watch(&STOP_REQUESTED, &LOOP_DONE, GRACE, Duration::from_millis(50), || {
            exec.kill_running(); // no tool left behind
            std::process::exit(128 + SIGNAL_RECEIVED.load(Ordering::SeqCst));
        });
    });
}

/// Should the loop stop? ("q" or a stop signal received.)
pub fn should_exit(app: &App, done: &AtomicBool) -> bool {
    app.should_quit || done.load(Ordering::SeqCst)
}

/// Command-line options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// Tab shown on startup (`--tab <name>`).
    pub tab: Tab,
    /// The Settings page to open on (`--page <slug>`, or `--tab settings/<slug>`, which is how the
    /// daemon passes it on); an unknown page is none, which opens the first.
    pub page: Option<Page>,
    /// The Diag tab's preset to open on startup (`--preset <slug>`, only with `--tab diagnostics`).
    pub preset: Option<Preset>,
    /// The tool to run before the first draw (`--tool <mixer|network|bluetooth|connections>`).
    pub tool: Option<External>,
    /// The token of the window the daemon manages (`--managed <token>`, internal): it names the
    /// control socket and the busy lock this process serves.
    pub managed: Option<String>,
}

/// `alpheus [--tab <name>] [--preset <slug> | --tool <name>] [--managed <token>]`, also the
/// `--option=value` forms; a preset needs `--tab diagnostics`. The error is a message for the user: main shows it and exits with code 2.
pub fn parse_options(args: &[String]) -> Result<Options, String> {
    let mut tab = Tab::Home;
    let mut page = None;
    let mut asked_page = false;
    let mut preset = None;
    let mut tool = None;
    let mut managed = None;
    let mut i = 0;
    while i < args.len() {
        if let Some(value) = option_value(args, &mut i, "--tab", "a tab name")? {
            // `settings/notifications`: the page rides on the tab's name.
            let (name, on) = value.split_once('/').map_or((value, None), |(t, p)| (t, Some(p)));
            tab = Tab::from_slug(name).ok_or_else(|| unknown("tab", value, Tab::ALL.iter().map(|t| t.slug())))?;
            if let Some(on) = on {
                (page, asked_page) = (crate::app::center::tabs::settings::listed_page(on), true);
            }
        } else if let Some(value) = option_value(args, &mut i, "--page", "a page name")? {
            (page, asked_page) = (crate::app::center::tabs::settings::listed_page(value), true);
        } else if let Some(value) = option_value(args, &mut i, "--preset", "a preset name")? {
            preset = Some(Preset::from_slug(value).ok_or_else(|| unknown("preset", value, Preset::ALL.iter().map(|p| p.slug())))?);
        } else if let Some(value) = option_value(args, &mut i, "--tool", "a tool name")? {
            tool = Some(External::from_slug(value).ok_or_else(|| unknown("tool", value, External::ALL.iter().map(|e| e.slug())))?);
        } else if let Some(value) = option_value(args, &mut i, "--managed", "a token")? {
            if !center_control::token::token_ok(value) {
                return Err("--managed expects the daemon's token".to_string());
            }
            managed = Some(value.to_string());
        } else {
            let a = &args[i];
            return Err(format!("unknown option: \"{a}\" (usage: alpheus [--terminal] [--tab <name>] [--preset <slug> | --tool <name>])"));
        }
        i += 1;
    }
    if asked_page && tab != Tab::Settings {
        return Err("--page needs --tab settings".to_string());
    }
    if preset.is_some() && tab != Tab::Diagnostics {
        return Err("--preset needs --tab diagnostics".to_string());
    }
    if preset.is_some() && tool.is_some() {
        return Err("--tool cannot go with --preset".to_string());
    }
    Ok(Options { tab, page, preset, tool, managed })
}

/// The value of option `name` when `args[*i]` is it, as `--name=value` or `--name value` (then `*i`
/// moves onto the value); None when `args[*i]` is another argument.
fn option_value<'a>(args: &'a [String], i: &mut usize, name: &str, expects: &str) -> Result<Option<&'a str>, String> {
    let a = args[*i].as_str();
    if a == name {
        *i += 1;
        let value = args.get(*i).map(String::as_str).ok_or_else(|| format!("{name} expects {expects}"))?;
        return Ok(Some(value));
    }
    Ok(a.strip_prefix(name).and_then(|rest| rest.strip_prefix('=')))
}

/// The error for a `kind` ("tab", "preset", "tool") that `value` is not one of.
fn unknown<'a>(kind: &str, value: &str, names: impl Iterator<Item = &'a str>) -> String {
    let names: Vec<&str> = names.collect();
    format!("unknown {kind}: \"{value}\" (expected: {})", names.join(", "))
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
    app.wifi_share = alpheus_common::radios::quick_argv::qr_program(std::env::current_exe(), Path::is_file);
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

/// Cleanup guard: as long as it's alive, its destruction (normal return of
/// `run`, an early `?` such as `EnableMouseCapture`'s, or a panic unwinding
/// the stack) restores the terminal and kills any tool still running.
/// `Drop` runs in every one of these cases, unlike code placed after an exit
/// point, which a `?` or a panic can skip.
struct Cleanup {
    exec: Arc<SystemExecutor>,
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
pub fn backends_for(app: &App, exec: Arc<dyn crate::exec::Executor>, runtime_dir: std::path::PathBuf, env: worker::env::Env) -> Backends {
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

/// Runs the control center until the user quits or a stop signal arrives.
pub fn run(options: Options) -> io::Result<()> {
    install_signals()?;
    let mut app = build_app(&config_dir(), options.tab, Instant::now());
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
    spawn_guard(exec.clone());
    let r = {
        let mut terminal = ratatui::init(); // also installs terminal restoration on panic
        let _cleanup = Cleanup { exec };
        // A socket that cannot be bound leaves a window that works and is never asked anything.
        let control = options.managed.as_deref().and_then(|t| managed::Control::bind(&center_control::token::dir(), t).ok());
        execute!(io::stdout(), EnableMouseCapture, EnableFocusChange)
            .and_then(|_| event_loop(&mut terminal, app, options.tool, control, &tx, &rx, &*displays))
    }; // Cleanup runs here
    LOOP_DONE.store(true, Ordering::SeqCst);
    r
}

/// The time a turn waits for input: the loop's only timer, so nothing wakes the process more often.
pub const TURN: Duration = Duration::from_millis(100);

/// What differs between the versions of the control center in a turn: how the screen is drawn, how
/// an external tool takes the window, and how input is waited for. Everything else is `turn`.
pub trait Front {
    /// Draws the app's screen, keeping the regions it drew for the clicks `wait` hands over.
    fn draw(&mut self, app: &App) -> io::Result<()>;
    /// Opens the external tool the app asked for, if it did: true once it ran (the turn ends there).
    fn tools(&mut self, app: &mut App) -> io::Result<bool>;
    /// Waits up to `TURN` for input and gives it to the app.
    fn wait(&mut self, app: &mut App) -> io::Result<()>;
}

/// How a turn ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    Continue,
    /// The app was closed (`close` ran): the loop returns.
    Done,
}

/// One turn of the loop: stop check (then `close`),
/// the app's requests to the worker, the draw, the quit check (then `close`), the external tools,
/// the wait for input, the worker's answers, `App::on_tick`.
pub fn turn(
    front: &mut impl Front,
    app: &mut App,
    stop: &AtomicBool,
    tx: &Sender<Request>,
    rx: &Receiver<Update>,
    displays: &dyn Displays,
) -> io::Result<Flow> {
    if should_exit(app, stop) {
        close(app, tx, rx, displays, CLOSE_WAIT);
        return Ok(Flow::Done);
    }
    for r in app.take_requests() {
        let _ = tx.send(r);
    }
    front.draw(app)?;
    if app.should_quit {
        close(app, tx, rx, displays, CLOSE_WAIT);
        return Ok(Flow::Done);
    }
    if front.tools(app)? {
        return Ok(Flow::Continue);
    }
    front.wait(app)?;
    while let Ok(u) = rx.try_recv() {
        app.on_update(u, Instant::now());
    }
    app.on_tick(Instant::now());
    Ok(Flow::Continue)
}

/// The loop: see the header. It returns when `turn` says `Done`; the `Cleanup` guard restores the
/// terminal after it.
fn event_loop(
    terminal: &mut DefaultTerminal,
    mut app: App,
    tool: Option<External>,
    control: Option<managed::Control>,
    tx: &Sender<Request>,
    rx: &Receiver<Update>,
    displays: &dyn Displays,
) -> io::Result<()> {
    let mut front = TerminalFront { terminal, hits: ui::hit_map::HitMap::default(), control };
    managed::run_loop(&mut front, &mut app, tool, &STOP_REQUESTED, tx, rx, displays)
    // (the Cleanup guard restores the terminal and kills the tools)
}

#[cfg(test)]
mod tests;
