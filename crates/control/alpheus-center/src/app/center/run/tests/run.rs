//! The tests of the program's loop (`run/mod.rs`): a turn, the close, the options.

use crate::app::center::App;
use crate::app::center::run::flow::{Flow, turn};
use crate::app::center::run::front::Front;
use crate::app::center::run::options::{Options, parse_options};
use crate::app::center::run::{
    CLOSE_WAIT, backends_for, build_app, close, launcher, open_preset, revert_on_close, should_exit, wifi_share_program,
};
use crate::app::center::testing::ready_app;
use crate::backends::set::Backends;
use crate::run::tools::newt;
use crate::run::worker;
use crate::run::worker::domain::Domain;
use crate::run::worker::request::Request;
use crate::run::worker::update::Update;
use crate::state::intent::external::External;
use crate::state::tab::Tab;
use alpheus_common::settings::keys::page::Page;
use alpheus_ipc::backends::power::session_commands::SessionCommands;
use alpheus_ipc::diagnostics::query::preset::Preset;
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use crate::app::center::testing::FakeDisplays;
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

#[test]
fn the_share_program_is_found_on_the_injected_path() {
    let dir = alpheus_common::temp_path::TempPath::dir("run-wifi-qr");
    std::fs::write(dir.join("alpheus-wifi-qr"), b"").unwrap();
    let path = dir.as_os_str().to_owned();
    let env: worker::env::Env = Arc::new(move |k| (k == "PATH").then(|| path.clone()));
    let exe = std::path::Path::new("/nonexistent/alpheus");
    assert_eq!(wifi_share_program(&env, exe), Some(dir.join("alpheus-wifi-qr")));
    // No `$PATH` and nothing beside the program: none, so no Share row (`share_shows_only_with_the_program`).
    assert_eq!(wifi_share_program(&fake_env(&[]), exe), None);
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
    use alpheus_ipc::diagnostics::query::preset::Preset;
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
    use alpheus_ipc::diagnostics::query::preset::Preset;
    let dir = alpheus_common::temp_path::TempPath::new("run-preset");
    let mut a = build_app(&dir, Tab::Diagnostics, Instant::now());
    open_preset(&mut a, Preset::OutOfMemory);
    let crate::app::center::tabs::diagnostics::view::View::Journal(j) = &a.diag.view else { panic!("the journal is open") };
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
    use alpheus_ipc::backends::power::action::PowerAction;
    let dir = alpheus_common::temp_path::TempPath::new("run-backends-session");
    let f = Arc::new(FakeExecutor::new());
    f.ok("session-logout", "");
    // The program is looked up on $PATH before it starts.
    let bin = alpheus_common::temp_path::TempPath::dir("run-backends-session-bin");
    std::fs::write(bin.join("session-logout"), "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(bin.join("session-logout"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let path: crate::backends::env::Env = Arc::new({
        let p = bin.as_os_str().to_owned();
        move |k| (k == "PATH").then(|| p.clone())
    });
    let mut a = build_app(&dir, Tab::Power, Instant::now());
    a.session = crate::app::center::testing::full_session();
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
    b.displays = fake;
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
    /// The worker's end of the updates: held, so the loop never finds the worker stopped.
    _worker: Sender<Update>,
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
    fn wait(&mut self, app: &mut App, _: Duration) -> io::Result<bool> {
        self.log.borrow_mut().push("wait".into());
        app.should_quit = self.quit_on_wait;
        Ok(false)
    }
}

fn probe(tool: bool, quit_on_wait: bool) -> (Probe, Sender<Request>, Receiver<Update>, Log) {
    let (tx, sent) = std::sync::mpsc::channel::<Request>();
    let (worker, rx) = std::sync::mpsc::channel::<Update>();
    let log = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    (Probe { log: log.clone(), sent, tool, quit_on_wait, _worker: worker }, tx, rx, log)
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
    assert_eq!(seen[1], "tools");
    // Nothing answers here: the wait is cut in slices (`tests/flow.rs`), waits only.
    assert!(seen.len() > 2 && seen[2..].iter().all(|s| s == "wait"), "{seen:?}");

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
