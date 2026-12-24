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
use super::diagnostics::DiagItem;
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

pub mod managed;
mod terminal;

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
                (page, asked_page) = (super::settings::listed_page(on), true);
            }
        } else if let Some(value) = option_value(args, &mut i, "--page", "a page name")? {
            (page, asked_page) = (super::settings::listed_page(value), true);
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
mod tests {
    use super::*;
    use crate::app::testing::ready_app;

    use crate::app::testing::FakeDisplays;
    use crate::exec::fake::FakeExecutor;
    use crate::run::worker::{fetch::fetch, op::Op};

    fn fake_env(pairs: &'static [(&'static str, &'static str)]) -> worker::env::Env {
        Arc::new(move |k| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| std::ffi::OsString::from(v)))
    }

    #[test]
    fn the_launcher_is_fed_the_palette_decision_of_the_environment() {
        assert_eq!(launcher(&fake_env(&[])).newt_colors(), Some(newt::NEWT_PALETTE));
        assert_eq!(launcher(&fake_env(&[("NEWT_COLORS", "")])).newt_colors(), None);
        assert_eq!(launcher(&fake_env(&[("NEWT_COLORS_FILE", "/x")])).newt_colors(), None);
    }

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    fn opts(tab: Tab, preset: Option<Preset>) -> Options {
        Options { tab, page: None, preset, tool: None, managed: None }
    }

    #[test]
    fn tool_and_managed_parse() {
        let o = parse_options(&args(&["--tool", "network", "--managed", "42-1"])).unwrap();
        assert_eq!(o.tool, Some(External::Network));
        assert_eq!(o.managed.as_deref(), Some("42-1"));
        assert_eq!(parse_options(&args(&["--tool=mixer"])).unwrap().tool, Some(External::Mixer));
        assert_eq!(parse_options(&args(&["--managed=7-8"])).unwrap().managed.as_deref(), Some("7-8"));
        let e = parse_options(&args(&["--tool", "weather"])).unwrap_err();
        assert!(e.contains("weather") && e.contains("mixer, network, bluetooth"), "{e}");
        assert!(parse_options(&args(&["--tool"])).unwrap_err().contains("expects"));
        let both = parse_options(&args(&["--tab", "diagnostics", "--preset", "usb", "--tool", "mixer"]));
        assert!(both.unwrap_err().contains("--tool"));
    }

    #[test]
    fn a_bad_token_is_refused() {
        for t in ["", "x", "1", "1-", "-1", "1-2-3", "../1-2", "1-2/../x", "12345678901234567890-12345"] {
            assert!(parse_options(&args(&["--managed", t])).is_err(), "{t:?}");
        }
        assert!(parse_options(&args(&["--managed"])).unwrap_err().contains("expects"));
    }

    #[test]
    fn the_command_line_options_are_read() {
        assert_eq!(parse_options(&[]), Ok(opts(Tab::Home, None)));
        assert_eq!(parse_options(&args(&["--tab", "sound"])), Ok(opts(Tab::Sound, None)));
        assert_eq!(parse_options(&args(&["--tab=Network"])), Ok(opts(Tab::Network, None)));
        assert_eq!(parse_options(&args(&["--tab", "displays"])), Ok(opts(Tab::Displays, None)));
        assert_eq!(parse_options(&args(&["--tab", "diagnostics"])), Ok(opts(Tab::Diagnostics, None)));
        assert_eq!(parse_options(&args(&["--tab=diag"])), Ok(opts(Tab::Diagnostics, None)));
        let e = parse_options(&args(&["--tab", "weather"])).unwrap_err();
        assert!(e.contains("weather") && e.contains("home, sound"), "{e}");
        assert!(parse_options(&args(&["--tab"])).unwrap_err().contains("expects"));
        assert!(parse_options(&args(&["-v"])).unwrap_err().contains("unknown option"));
    }

    #[test]
    fn parse_options_accepts_a_preset_with_the_diagnostics_tab() {
        use crate::diagnostics::query::preset::Preset;
        let want = Ok(opts(Tab::Diagnostics, Some(Preset::Usb)));
        assert_eq!(parse_options(&args(&["--tab", "diagnostics", "--preset", "usb"])), want);
        assert_eq!(parse_options(&args(&["--preset=usb", "--tab=diag"])), want, "the order does not matter");
        for p in Preset::ALL {
            let r = parse_options(&args(&["--tab", "diagnostics", "--preset", p.slug()]));
            assert_eq!(r, Ok(opts(Tab::Diagnostics, Some(p))));
        }
        let e = parse_options(&args(&["--tab", "diagnostics", "--preset", "weather"])).unwrap_err();
        assert!(e.contains("weather") && e.contains("errors, usb"), "{e}");
        assert!(parse_options(&args(&["--tab", "diagnostics", "--preset"])).unwrap_err().contains("expects"));
    }

    #[test]
    fn a_settings_page_is_read_from_the_flag_or_the_tab_word() {
        let want = |page| Ok(Options { page, ..opts(Tab::Settings, None) });
        assert_eq!(parse_options(&args(&["--tab", "settings"])), want(None));
        assert_eq!(parse_options(&args(&["--tab", "settings", "--page", "notifications"])), want(Some(Page::Notifications)));
        assert_eq!(parse_options(&args(&["--page=automations", "--tab=prefs"])), want(Some(Page::Automations)));
        // The daemon passes the page on the tab's word.
        assert_eq!(parse_options(&args(&["--tab", "settings/launcher"])), want(Some(Page::Launcher)));
        // An unknown page, and Appearance (its own tab), open the first.
        assert_eq!(parse_options(&args(&["--tab", "settings", "--page", "nonsense"])), want(None));
        assert_eq!(parse_options(&args(&["--tab", "settings", "--page", "appearance"])), want(None));
        assert!(parse_options(&args(&["--tab", "sound", "--page", "bar"])).unwrap_err().contains("--tab settings"));
        assert!(parse_options(&args(&["--tab", "sound/bar"])).is_err());
    }

    #[test]
    fn a_preset_without_the_diagnostics_tab_is_refused() {
        assert!(parse_options(&args(&["--preset", "usb"])).unwrap_err().contains("diagnostics"));
        assert!(parse_options(&args(&["--tab", "sound", "--preset", "usb"])).unwrap_err().contains("diagnostics"));
    }

    #[test]
    fn a_preset_opens_its_journal_on_the_diagnostics_tab() {
        use crate::diagnostics::query::preset::Preset;
        let dir = alpheus_common::temp_path::TempPath::new("run-preset");
        let mut a = build_app(&dir, Tab::Diagnostics, Instant::now());
        open_preset(&mut a, Preset::OutOfMemory);
        let crate::app::diagnostics::View::Journal(j) = &a.diag.view else { panic!("the journal is open") };
        assert_eq!(j.query.preset, Preset::OutOfMemory);
    }

    /// The Power tab follows bar.toml's `[quick]` (the bar's own session commands): a command
    /// given shows its button, an empty one hides it, the file's other keys are not ours.
    #[test]
    fn bar_toml_quick_commands_shape_the_power_tab() {
        let dir = alpheus_common::temp_path::TempPath::dir("run-power-session");
        std::fs::write(dir.join("bar.toml"), "height = 24\n[quick]\nlogout = [\"session-logout\"]\nreboot = []\n").unwrap();
        let a = build_app(&dir, Tab::Power, Instant::now());
        let power: Vec<_> = a.items().into_iter().map(|i| format!("{i:?}")).collect();
        assert_eq!(power.len(), 3, "{power:?}");
        assert!(power.iter().any(|i| i.contains("Logout")) && !power.iter().any(|i| i.contains("Reboot")), "{power:?}");
        assert!(a.status.warning.is_none(), "{:?}", a.status.warning);
        // A broken bar.toml is a warning, and the neutral defaults.
        std::fs::write(dir.join("bar.toml"), "[quick\n").unwrap();
        let b = build_app(&dir, Tab::Power, Instant::now());
        assert_eq!(b.items().len(), 3);
        assert!(!format!("{:?}", b.items()).contains("Logout"));
        assert!(b.status.warning.as_deref().is_some_and(|w| w.starts_with("bar.toml invalid")));
    }

    /// Keep awake follows bar.toml from the very first read: a toggle gives the tile and its read,
    /// no toggle (or a bar.toml the bar refuses) gives neither.
    #[test]
    fn bar_toml_keep_awake_shapes_the_first_read_of_home() {
        let dir = alpheus_common::temp_path::TempPath::dir("run-keep-awake");
        let reads = |a: &mut App| -> Vec<Domain> {
            a.take_requests()
                .into_iter()
                .flat_map(|r| match r {
                    Request::Refresh(ds) => ds,
                    other => panic!("{other:?}"),
                })
                .collect()
        };
        std::fs::write(dir.join("bar.toml"), "[quick]\nkeep_awake = { toggle = [\"my-awake\"] }\n").unwrap();
        let mut a = build_app(&dir, Tab::Home, Instant::now());
        assert!(reads(&mut a).contains(&Domain::KeepAwake));
        assert_eq!(a.items().len(), 7);
        for text in ["[quick]\nstep = 5\n", "[quick]\nkeep_awake = { toggle = [\"x\"], state = \"proc:x\" }\n"] {
            std::fs::write(dir.join("bar.toml"), text).unwrap();
            let mut b = build_app(&dir, Tab::Home, Instant::now());
            assert!(!reads(&mut b).contains(&Domain::KeepAwake), "{text}");
            assert_eq!(b.items().len(), 6, "{text}");
        }
        assert!(std::fs::remove_file(dir.join("bar.toml")).is_ok());
        let mut c = build_app(&dir, Tab::Home, Instant::now());
        assert!(!reads(&mut c).contains(&Domain::KeepAwake), "no bar.toml");
    }

    /// What the Power buttons run is what `run` wires from the app's `session`.
    #[test]
    fn the_backends_run_the_apps_session_commands() {
        use crate::backends::PowerAction;
        let dir = alpheus_common::temp_path::TempPath::new("run-backends-session");
        let f = Arc::new(FakeExecutor::new());
        f.ok("session-logout", "");
        // The program is looked up on $PATH before it starts.
        let bin = alpheus_common::temp_path::TempPath::dir("run-backends-session-bin");
        std::fs::write(bin.join("session-logout"), "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(bin.join("session-logout"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let path: alpheus_common::backends::env::Env = Arc::new({
            let p = bin.as_os_str().to_owned();
            move |k| (k == "PATH").then(|| p.clone())
        });
        let mut a = build_app(&dir, Tab::Power, Instant::now());
        a.session = crate::app::testing::full_session();
        let b = backends_for(&a, f.clone(), dir.to_path_buf(), path);
        assert_eq!(b.power.perform(PowerAction::Logout), Ok(()));
        assert_eq!(f.calls(), vec!["session-logout".to_string()]);
        a.session = SessionCommands::default();
        assert!(backends_for(&a, f, dir.to_path_buf(), worker::env::empty_env()).power.perform(PowerAction::Logout).is_err());
    }

    #[test]
    fn opening_on_a_tab_only_reads_its_domains() {
        let dir = std::env::temp_dir().join("alpheus-tab-no-config");
        let mut a = build_app(&dir, Tab::Sound, Instant::now());
        assert_eq!(a.tab, Tab::Sound);
        assert_eq!(a.take_requests(), vec![Request::Refresh(Tab::Sound.domains().to_vec())]);
    }

    /// The daemon decides where the tab works: under Sway as under any
    /// compositor, opening on the tab reads the displays, and what the daemon answers fills it.
    #[test]
    fn the_tab_is_available_under_sway() {
        let dir = alpheus_common::temp_path::TempPath::new("run-tab-under-sway");
        let mut a = build_app(&dir, Tab::Displays, Instant::now());
        assert_eq!(a.take_requests(), vec![Request::Refresh(vec![Domain::Displays, Domain::NightAuto])]);
        let mut b = Backends::system_isolated(Arc::new(FakeExecutor::new()), dir.to_path_buf());
        let fake = Arc::new(FakeDisplays::default());
        b.displays = fake.clone();
        a.on_update(fetch(&b, Domain::Displays), Instant::now());
        assert_eq!(a.items().len(), 4, "the profile bar and three outputs: {:?}", a.items());
        a.toggle_output("HDMI-A-1", Instant::now());
        assert!(a.trial_open(), "a change is tried");
    }

    /// Closing with a trial waiting reverts it in the daemon at once; a kept trial, or none, sends
    /// nothing.
    #[test]
    fn closing_mid_trial_sends_revert() {
        let mut a = ready_app();
        a.go_tab(Tab::Displays, Instant::now());
        a.toggle_output("HDMI-A-1", Instant::now());
        let fake = FakeDisplays::default();
        revert_on_close(&a, &fake);
        assert_eq!(fake.calls(), vec!["revert"]);
        // Best effort: a daemon gone changes nothing to the close.
        *fake.answer.lock().unwrap() = Err("the alpheus daemon is not running".into());
        revert_on_close(&a, &fake);
        assert_eq!(fake.calls().len(), 2);

        let fake = FakeDisplays::default();
        revert_on_close(&ready_app(), &fake);
        let t0 = Instant::now();
        let tried = a.take_requests().into_iter().find_map(|r| match r {
            Request::Do(op @ Op::TryDisplays(_)) => Some(op),
            _ => None,
        });
        a.on_update(Update::Done(tried.expect("a try sent"), Ok(())), t0);
        a.keep_answer(true);
        revert_on_close(&a, &fake);
        assert!(fake.calls().is_empty(), "no trial, or kept: {:?}", fake.calls());
    }

    /// Closing with a displays action still in the worker sends what is
    /// queued and waits for its answer before deciding on the revert: a Keep pressed just before
    /// quitting reaches the daemon, a try is answered before the close-time revert follows it.
    #[test]
    fn closing_waits_for_a_pending_displays_action() {
        // A worker answering each action after `delay`, recording them in order.
        fn worker(delay: Duration) -> (Sender<Request>, Receiver<Update>, Arc<std::sync::Mutex<Vec<String>>>) {
            let (tx_req, rx_req) = std::sync::mpsc::channel::<Request>();
            let (tx_up, rx_up) = std::sync::mpsc::channel::<Update>();
            let log = Arc::new(std::sync::Mutex::new(Vec::new()));
            let seen = log.clone();
            std::thread::spawn(move || {
                while let Ok(r) = rx_req.recv() {
                    if let Request::Do(op) = r {
                        std::thread::sleep(delay);
                        seen.lock().unwrap().push(format!("{op:?}").split('(').next().unwrap().to_string());
                        let _ = tx_up.send(Update::Done(op, Ok(())));
                    }
                }
            });
            (tx_req, rx_up, log)
        }
        let t0 = Instant::now();
        // Keep pressed, not sent yet: closing sends it and waits for it; nothing reverted.
        let mut a = ready_app();
        a.go_tab(Tab::Displays, t0);
        a.toggle_output("HDMI-A-1", t0);
        let tried = a.take_requests().into_iter().find_map(|r| match r {
            Request::Do(op @ Op::TryDisplays(_)) => Some(op),
            _ => None,
        });
        a.on_update(Update::Done(tried.expect("a try sent"), Ok(())), t0);
        a.keep_answer(true);
        let (tx, rx, log) = worker(Duration::from_millis(50));
        let fake = FakeDisplays::default();
        close(&mut a, &tx, &rx, &fake, CLOSE_WAIT);
        assert_eq!(*log.lock().unwrap(), vec!["KeepDisplays"]);
        assert!(!a.is_pending(Domain::Displays), "the keep's answer was waited for");
        assert!(fake.calls().is_empty(), "kept: {:?}", fake.calls());

        // A try still in the worker: answered first, then reverted.
        let mut a = ready_app();
        a.go_tab(Tab::Displays, t0);
        a.take_requests();
        a.toggle_output("HDMI-A-1", t0);
        let (tx, rx, log) = worker(Duration::from_millis(50));
        let fake = FakeDisplays::default();
        close(&mut a, &tx, &rx, &fake, CLOSE_WAIT);
        assert_eq!(*log.lock().unwrap(), vec!["TryDisplays"]);
        assert!(!a.is_pending(Domain::Displays), "the try's answer came before the revert");
        assert_eq!(fake.calls(), vec!["revert"]);

        // A worker that never answers: the close waits no longer than its bound, then reverts.
        let mut a = ready_app();
        a.go_tab(Tab::Displays, t0);
        a.take_requests();
        a.toggle_output("HDMI-A-1", t0);
        let (tx, rx, _log) = worker(Duration::from_secs(3600));
        let fake = FakeDisplays::default();
        let start = Instant::now();
        close(&mut a, &tx, &rx, &fake, Duration::from_millis(100));
        assert!(start.elapsed() < Duration::from_secs(1), "{:?}", start.elapsed());
        assert_eq!(fake.calls(), vec!["revert"]);
        assert_eq!(CLOSE_WAIT, Duration::from_secs(2));
    }

    #[test]
    fn display_profiles_loaded_at_startup() {
        let dir = alpheus_common::temp_path::TempPath::dir("run-displays");
        let a = build_app(&dir, Tab::Home, Instant::now());
        assert!(a.displays.profiles.is_empty());
        assert_eq!(a.status.warning, None, "missing file: no message");
        assert!(!a.displays.profiles_invalid, "missing: saving will create it");
        std::fs::write(dir.join("displays.toml"), "[[profile]]\nname = \"Bureau\"\n").unwrap();
        let a = build_app(&dir, Tab::Home, Instant::now());
        assert_eq!(a.displays.profiles.len(), 1);
        assert_eq!(a.displays.profiles_path, Some(dir.join("displays.toml")));
        assert_eq!(a.status.warning, None);
        assert!(!a.displays.profiles_invalid);
        std::fs::write(dir.join("displays.toml"), "[[profile]\n").unwrap();
        let a = build_app(&dir, Tab::Home, Instant::now());
        assert!(a.displays.profiles.is_empty());
        assert!(a.status.warning.as_deref().unwrap_or("").starts_with("invalid displays.toml"), "{:?}", a.status.warning);
        assert!(a.displays.profiles_invalid, "invalid file: saving refused");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_exit_code_follows_how_the_loop_ended() {
        let mut a = ready_app();
        let done = AtomicBool::new(false);
        assert!(!should_exit(&a, &done));
        done.store(true, Ordering::SeqCst);
        assert!(should_exit(&a, &done), "signal received: the loop exits");
        done.store(false, Ordering::SeqCst);
        a.should_quit = true;
        assert!(should_exit(&a, &done));
    }

    /// A front that only writes down what the turn asks of it, and what the worker had been sent
    /// when the draw came.
    type Log = std::rc::Rc<std::cell::RefCell<Vec<String>>>;

    struct Probe {
        log: Log,
        sent: Receiver<Request>,
        tool: bool,
        quit_on_wait: bool,
    }

    impl Front for Probe {
        fn draw(&mut self, _: &App) -> io::Result<()> {
            let n = self.sent.try_iter().count();
            self.log.borrow_mut().push(format!("draw after {n} requests"));
            Ok(())
        }
        fn tools(&mut self, _: &mut App) -> io::Result<bool> {
            self.log.borrow_mut().push("tools".into());
            Ok(self.tool)
        }
        fn wait(&mut self, app: &mut App) -> io::Result<()> {
            self.log.borrow_mut().push("wait".into());
            app.should_quit = self.quit_on_wait;
            Ok(())
        }
    }

    fn probe(tool: bool, quit_on_wait: bool) -> (Probe, Sender<Request>, Receiver<Update>, Log) {
        let (tx, sent) = std::sync::mpsc::channel::<Request>();
        let (_up, rx) = std::sync::mpsc::channel::<Update>();
        let log = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        (Probe { log: log.clone(), sent, tool, quit_on_wait }, tx, rx, log)
    }

    /// Requests go to the worker before the draw, a stop closes before anything is drawn, a tool
    /// ends the turn before the wait.
    #[test]
    fn a_turn_sends_then_draws_then_runs_tools_then_waits() {
        let t0 = Instant::now();
        let never = AtomicBool::new(false);
        let fake = FakeDisplays::default();

        // The app's queued requests reach the worker before the draw; the wait comes last.
        let (mut front, tx, rx, log) = probe(false, false);
        let mut a = ready_app();
        a.go_tab(Tab::Sound, t0);
        assert_eq!(turn(&mut front, &mut a, &never, &tx, &rx, &fake).unwrap(), Flow::Continue);
        let seen = log.borrow().clone();
        assert!(seen[0].starts_with("draw after ") && seen[0] != "draw after 0 requests", "{seen:?}");
        assert_eq!(seen[1..], ["tools", "wait"]);

        // A tool that ran ends the turn: no wait.
        let (mut front, tx, rx, log) = probe(true, false);
        assert_eq!(turn(&mut front, &mut ready_app(), &never, &tx, &rx, &fake).unwrap(), Flow::Continue);
        assert_eq!(log.borrow()[1..], ["tools"]);

        // A quit asked for during the wait: the next turn closes before it draws.
        let (mut front, tx, rx, log) = probe(false, true);
        let mut a = ready_app();
        assert_eq!(turn(&mut front, &mut a, &never, &tx, &rx, &fake).unwrap(), Flow::Continue);
        assert_eq!(turn(&mut front, &mut a, &never, &tx, &rx, &fake).unwrap(), Flow::Done);
        assert_eq!(log.borrow().len(), 3, "nothing drawn after the quit: {:?}", log.borrow());

        // A stop (a signal) with a trial open: the close reverts it, and nothing was drawn.
        let (mut front, tx, rx, log) = probe(false, false);
        let mut a = ready_app();
        a.go_tab(Tab::Displays, t0);
        a.toggle_output("HDMI-A-1", t0);
        let stop = AtomicBool::new(true);
        let fake = FakeDisplays::default();
        assert_eq!(turn(&mut front, &mut a, &stop, &tx, &rx, &fake).unwrap(), Flow::Done);
        assert!(log.borrow().is_empty(), "closed before the draw: {:?}", log.borrow());
        assert_eq!(fake.calls(), vec!["revert"]);
    }
}
