//! Tests of the managed window's glue: `Center` over a `FakeExecutor` whose children the test ends. The press's own
//! tests are with it, in `alpheus-settings`.

use super::*;
use alpheus_compositor::state::{compositor_state::CompositorState, toplevel::Toplevel};
use alpheus_ipc::launcher_ipc::verbs::center::CenterAsk;
use alpheus_ipc::launcher_ipc::verbs::center::then::CenterThen;
use alpheus_notify::config_errors::{ConfigErrorsApp, Out};

fn top(selector: &str, class: &str, focused: bool) -> Toplevel {
    Toplevel { selector: selector.into(), class: class.into(), title: "t".into(), workspace: "1".into(), focused, pid: None }
}

fn state(tops: Vec<Toplevel>) -> CompositorState {
    CompositorState { toplevels: tops, ..Default::default() }
}

fn ask(tab: Option<&str>) -> CenterAsk {
    CenterAsk { tab: tab.map(String::from), then: None }
}

fn top_pid(selector: &str, focused: bool, pid: u32) -> Toplevel {
    Toplevel { pid: Some(pid), ..top(selector, "alpheus", focused) }
}

// The glue: `Center` over a `FakeExecutor` whose children the test ends.

use alpheus_common::exec::fake::FakeExecutor;
use alpheus_common::exec::scope::Spawner;
use alpheus_common::temp_path::TempPath;
use alpheus_common::theme::rgb::Rgb;
use alpheus_ipc::center_control::{self, busy::Busy, server::Server, show::Show};
use alpheus_ipc::config::terminals::window::TermColors;
use alpheus_ipc::launcher_ipc::reply::Reply;

struct Rig {
    exec: FakeExecutor,
    dir: TempPath,
    center: Center,
    spawner: Spawner,
    now: std::time::Instant,
    /// The configured terminal, and the `$PATH` it is looked up on (a `foot` in `dir`).
    terminal: &'static str,
    path_dirs: Vec<std::path::PathBuf>,
}

impl Rig {
    fn new(name: &str, spawner: Spawner) -> Rig {
        let exec = FakeExecutor::new();
        exec.watch_ok(if spawner == Spawner::SystemdScope { "systemd-run" } else { "foot" }, None);
        exec.ok("alpheus-wm focus-window id:7", "");
        let dir = TempPath::dir(name);
        std::fs::write(dir.join("foot"), "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(dir.join("foot"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let path_dirs = vec![dir.to_path_buf()];
        Rig { exec, dir, center: Center::new(), spawner, now: std::time::Instant::now(), terminal: "foot", path_dirs }
    }

    /// A press a while after the last one (the terminal started is old by then).
    fn press(&mut self, ask: &CenterAsk, compositor: Option<&CompositorState>) -> Reply {
        self.now += GRACE * 2;
        self.press_now(ask, compositor)
    }

    /// A press at once after the last one.
    fn press_now(&mut self, ask: &CenterAsk, compositor: Option<&CompositorState>) -> Reply {
        let terminal = alpheus_common::exec::argv::Argv::fixed(&[self.terminal, "-e"]);
        let focus = alpheus_common::exec::argv::Argv::fixed(&["alpheus-wm", "focus-window", "{window}"]);
        let colors = Some(TermColors { background: Rgb(1, 2, 3), foreground: Rgb(4, 5, 6), selection: Rgb(7, 8, 9) });
        let setup = Setup {
            exec: &self.exec,
            dir: &self.dir,
            path_dirs: &self.path_dirs,
            spawner: self.spawner,
            terminal: &terminal,
            focus: &focus,
            colors,
            now: self.now,
        };
        self.center.press(&setup, ask, compositor)
    }

    /// The token of the window started last, read from its command line.
    fn token(&self) -> String {
        self.token_of(self.exec.children().len() - 1)
    }

    /// The token of the `i`th window started.
    fn token_of(&self, i: usize) -> String {
        self.exec.children()[i].line().rsplit(' ').next().unwrap().to_string()
    }
}

fn ours_focused(focused: bool) -> CompositorState {
    state(vec![top("id:7", "alpheus", focused)])
}

#[test]
fn a_first_press_spawns_the_scoped_terminal() {
    let mut rig = Rig::new("center-first", Spawner::SystemdScope);
    assert_eq!(rig.press(&ask(None), None), Reply::Done);
    let line = rig.exec.children()[0].line();
    assert!(line.starts_with("systemd-run --user --scope --quiet --collect -- foot --app-id=alpheus "), "{line}");
    assert!(line.contains(" -o colors-dark.background=010203 "), "{line}");
    let token = rig.token();
    assert!(center_control::token::token_ok(&token), "{token}");
    assert!(line.ends_with(&format!(" -e alpheus --managed {token}")), "{line}");
    assert!(rig.center.exit_fd_to_watch().is_none(), "the fake gives no descriptor, nothing to watch");
}

#[test]
fn a_press_with_no_terminal_that_starts_is_an_error() {
    let mut rig = Rig::new("center-fails", Spawner::Detached);
    rig.exec.watch_err("foot", alpheus_common::exec::error::ExecError::NotFound);
    assert_eq!(rig.press(&ask(None), None), Reply::Error("the terminal could not start".into()));
    assert!(rig.center.exit_fd_to_watch().is_none());
    assert_eq!(rig.exec.children().len(), 0);
}

/// Under a systemd scope a missing terminal would start `systemd-run` and only fail inside it: it
/// is looked up first, nothing is run, and the press is said once on screen.
#[test]
fn a_missing_terminal_runs_nothing_and_is_said_once() {
    let mut rig = Rig::new("center-missing", Spawner::SystemdScope);
    rig.path_dirs.clear();
    let mut errors = ConfigErrorsApp::new(None);
    assert_eq!(rig.press(&ask(None), None), Reply::Error("the terminal could not start".into()));
    assert!(rig.exec.calls().is_empty() && rig.exec.children().is_empty(), "{:?}", rig.exec.calls());
    let Out::Notice(n) = rig.center.notice(&mut errors, true) else { panic!("said") };
    assert_eq!(n.body, "foot not found");
    rig.press(&ask(None), None);
    assert!(matches!(rig.center.notice(&mut errors, true), Out::Nothing), "said once");
}

/// A terminal given by its path is named by its file alone: the path may name the user.
#[test]
fn a_missing_terminal_given_by_path_is_named_without_its_directories() {
    let mut rig = Rig::new("center-missing-path", Spawner::Detached);
    rig.terminal = "/nonexistent/someone/bin/foot";
    rig.press(&ask(None), None);
    let Out::Notice(n) = rig.center.notice(&mut ConfigErrorsApp::new(None), true) else { panic!("said") };
    assert_eq!(n.body, "foot not found");
}

#[test]
fn a_terminal_that_starts_says_nothing_and_arms_the_notice_again() {
    let mut rig = Rig::new("center-rearm", Spawner::Detached);
    let mut errors = ConfigErrorsApp::new(None);
    let dirs = std::mem::take(&mut rig.path_dirs);
    rig.press(&ask(None), None);
    assert!(matches!(rig.center.notice(&mut errors, true), Out::Notice(_)));
    rig.path_dirs = dirs;
    assert_eq!(rig.press(&ask(None), None), Reply::Done);
    assert!(matches!(rig.center.notice(&mut errors, true), Out::Nothing));
    assert!(matches!(errors.terminal(Err("foot"), true), Out::Notice(_)), "a start forgot it");
}

#[test]
fn a_second_press_on_the_focused_window_terminates_our_child() {
    let mut rig = Rig::new("center-close", Spawner::Detached);
    rig.press(&ask(None), None);
    let c = ours_focused(true);
    assert_eq!(rig.press(&ask(None), Some(&c)), Reply::Done);
    let child = &rig.exec.children()[0];
    assert_eq!(child.terminates(), 1);
    assert!(!child.killed() && rig.exec.children().len() == 1);
    // Only the terminal and the focus program were ever started: no signal tool, never the app id alone.
    assert!(rig.exec.calls().iter().all(|l| !l.contains("kill") && !l.starts_with("alpheus")), "{:?}", rig.exec.calls());
}

#[test]
fn a_busy_window_is_not_closed() {
    let mut rig = Rig::new("center-busy", Spawner::Detached);
    rig.press(&ask(None), None);
    let _held = Busy::hold(&rig.dir, &rig.token()).unwrap();
    assert_eq!(rig.press(&ask(None), Some(&ours_focused(true))), Reply::Done);
    assert_eq!(rig.exec.children()[0].terminates(), 0);
}

#[test]
fn an_unfocused_window_is_focused_through_the_template() {
    let mut rig = Rig::new("center-focus", Spawner::Detached);
    rig.press(&ask(None), None);
    rig.press(&ask(None), Some(&ours_focused(false)));
    assert_eq!(rig.exec.calls().last().unwrap(), "alpheus-wm focus-window id:7");
    assert_eq!(rig.exec.children()[0].terminates(), 0);
}

#[test]
fn a_door_focuses_then_writes_show() {
    let mut rig = Rig::new("center-show", Spawner::Detached);
    rig.press(&ask(None), None);
    let server = Server::bind(&rig.dir, &rig.token()).unwrap();
    let door = CenterAsk { tab: Some("network".into()), then: Some(CenterThen::Tool("network".into())) };
    assert_eq!(rig.press(&door, Some(&ours_focused(false))), Reply::Done);
    assert_eq!(rig.exec.calls().last().unwrap(), "alpheus-wm focus-window id:7");
    let mut got = Vec::new();
    server.serve(&mut got);
    assert_eq!(got, [Show { tab: "network".into(), then: Some(CenterThen::Tool("network".into())) }]);
}

#[test]
fn the_end_removes_the_token_files() {
    let mut rig = Rig::new("center-end", Spawner::Detached);
    rig.press(&ask(None), None);
    let token = rig.token();
    let (sock, busy) = (center_control::token::socket_path(&rig.dir, &token), center_control::token::busy_path(&rig.dir, &token));
    let _server = Server::bind(&rig.dir, &token).unwrap();
    drop(Busy::hold(&rig.dir, &token).unwrap());
    assert!(sock.exists() && busy.exists());
    assert!(!rig.center.ended(&rig.dir, &token), "it still runs");
    rig.exec.children()[0].end(Some(0));
    assert!(rig.center.ended(&rig.dir, &token));
    assert!(!sock.exists() && !busy.exists());
    assert!(!rig.center.ended(&rig.dir, &token), "nothing is left to end");
}

#[test]
fn a_child_that_ends_at_once_is_forgotten_by_the_glue() {
    let mut rig = Rig::new("center-gone", Spawner::Detached);
    rig.press(&ask(None), None);
    rig.exec.children()[0].end(Some(0));
    // The next press, even with a window of our app id on screen, opens a new one.
    assert_eq!(rig.press(&ask(None), Some(&ours_focused(true))), Reply::Done);
    assert_eq!(rig.exec.children().len(), 2);
    let first = &rig.exec.children()[0];
    assert_eq!((first.terminates(), first.killed()), (0, false));
    assert!(!rig.exec.calls().iter().any(|l| l.starts_with("alpheus-wm")), "nothing is focused");
}

/// A window not found (a terminal with no app id, no window list) leaves the old terminal running.
fn start_two(rig: &mut Rig) {
    rig.press(&ask(None), None);
    rig.press(&ask(None), Some(&state(vec![top("id:8", "firefox", true)])));
}

#[test]
fn a_new_window_keeps_the_old_terminal_to_reap_it() {
    let mut rig = Rig::new("center-replace", Spawner::Detached);
    start_two(&mut rig);
    let first = &rig.exec.children()[0];
    // Never released while it runs: a released child that ends is a zombie nobody reaps.
    assert!(!first.released() && !first.killed() && first.terminates() == 0);
    assert_eq!(rig.center.retired_len(), 1);
}

#[test]
fn a_retired_terminal_is_reaped_when_it_ends() {
    let mut rig = Rig::new("center-reap", Spawner::Detached);
    start_two(&mut rig);
    let (old, new) = (rig.token_of(0), rig.token_of(1));
    let files = (center_control::token::socket_path(&rig.dir, &old), center_control::token::busy_path(&rig.dir, &old));
    let _server = Server::bind(&rig.dir, &old).unwrap();
    drop(Busy::hold(&rig.dir, &old).unwrap());
    assert!(!rig.center.ended(&rig.dir, &old), "it still runs");
    rig.exec.children()[0].end(Some(0));
    // Its own entry: the current window's token is not the retired one's.
    assert!(!rig.center.ended(&rig.dir, &new), "the current terminal still runs");
    assert!(rig.center.ended(&rig.dir, &old));
    assert_eq!(rig.center.retired_len(), 0);
    assert!(!files.0.exists() && !files.1.exists());
    assert!(!rig.exec.children()[1].released(), "the current one is untouched");
}

#[test]
fn a_retired_terminal_that_nobody_heard_is_reaped_at_the_next_press() {
    let mut rig = Rig::new("center-lazy", Spawner::Detached);
    start_two(&mut rig);
    rig.exec.children()[0].end(Some(0));
    rig.press(&ask(None), Some(&ours_focused(false)));
    assert_eq!(rig.center.retired_len(), 0, "an ended one is dropped without waiting for its watch");
}

#[test]
fn a_running_retired_terminal_is_never_released_and_is_reaped_when_it_ends() {
    let mut rig = Rig::new("center-bound", Spawner::Detached);
    let elsewhere = state(vec![top("id:8", "firefox", true)]);
    for _ in 0..8 {
        rig.press(&ask(None), Some(&elsewhere));
    }
    // Eight started, seven retired: none is let go while it runs (a released child that ends
    // is a zombie nobody reaps), however many there are.
    assert_eq!(rig.center.retired_len(), 7);
    assert!(rig.exec.children().iter().all(|c| !c.released() && !c.killed()));
    rig.exec.children()[0].end(Some(0));
    rig.press(&ask(None), Some(&elsewhere));
    assert_eq!(rig.center.retired_len(), 7, "the oldest was reaped, one more retired");
    assert!(rig.exec.children()[1..].iter().all(|c| !c.released()), "only the ended one is dropped");
}

#[test]
fn dropping_the_glue_lets_the_terminal_run_on() {
    let mut rig = Rig::new("center-drop", Spawner::Detached);
    rig.press(&ask(None), None);
    let child = rig.exec.children()[0].clone();
    drop(rig.center);
    assert!(child.released() && !child.killed(), "the window outlives the bar");
}

#[test]
fn the_press_compares_windows_with_our_child_pid() {
    let mut rig = Rig::new("center-pid", Spawner::Detached);
    rig.press(&ask(None), None);
    rig.exec.children()[0].set_pid(100);
    // A foreign window of the same app id is focused; ours (pid 100) is behind it.
    let c = state(vec![top_pid("id:7", false, 100), top_pid("id:9", true, 999)]);
    rig.press(&ask(None), Some(&c));
    assert_eq!(rig.exec.calls().last().unwrap(), "alpheus-wm focus-window id:7");
    assert_eq!(rig.exec.children()[0].terminates(), 0, "the foreign window is not ours to close");
    assert_eq!(rig.exec.children().len(), 1);
}

#[test]
fn a_press_right_after_a_start_opens_nothing() {
    let mut rig = Rig::new("center-young", Spawner::Detached);
    rig.press(&ask(None), None);
    assert_eq!(rig.press_now(&ask(None), Some(&state(vec![]))), Reply::Done);
    assert_eq!(rig.exec.children().len(), 1, "no second terminal");
    assert_eq!(rig.center.retired_len(), 0);
    assert!(!rig.exec.children()[0].released() && rig.exec.children()[0].terminates() == 0);
    // Past the grace, a window still not found is a terminal that never shows: a new one starts.
    rig.press(&ask(None), Some(&state(vec![])));
    assert_eq!(rig.exec.children().len(), 2);
}

#[test]
fn a_doors_tab_right_after_a_start_is_sent_and_nothing_opens() {
    let mut rig = Rig::new("center-young-tab", Spawner::Detached);
    rig.press(&ask(None), None);
    let server = Server::bind(&rig.dir, &rig.token()).unwrap();
    let door = CenterAsk { tab: Some("network".into()), then: None };
    assert_eq!(rig.press_now(&door, Some(&state(vec![]))), Reply::Done);
    assert_eq!(rig.exec.children().len(), 1, "no second terminal");
    assert!(!rig.exec.calls().iter().any(|l| l.starts_with("alpheus-wm")), "nothing is focused");
    let mut got = Vec::new();
    server.serve(&mut got);
    assert_eq!(got, [Show { tab: "network".into(), then: None }]);
}

#[test]
fn a_focus_that_does_not_start_is_an_error_reply() {
    // Nothing but the terminal is programmed: the focus command is not found.
    let exec = FakeExecutor::new();
    exec.watch_ok("foot", None);
    let dir = TempPath::dir("center-focus-failed");
    let terminal = alpheus_common::exec::argv::Argv::fixed(&["foot", "-e"]);
    let focus = alpheus_common::exec::argv::Argv::fixed(&["alpheus-wm", "focus-window", "{window}"]);
    let now = std::time::Instant::now();
    std::fs::write(dir.join("foot"), "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(dir.join("foot"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let path_dirs = [dir.to_path_buf()];
    let setup = |now| Setup {
        exec: &exec,
        dir: &dir,
        path_dirs: &path_dirs,
        spawner: Spawner::Detached,
        terminal: &terminal,
        focus: &focus,
        colors: None,
        now,
    };
    let mut center = Center::new();
    center.press(&setup(now), &CenterAsk { tab: None, then: None }, None);
    let window =
        Toplevel { selector: "id:7".into(), class: "alpheus".into(), title: "t".into(), workspace: "1".into(), focused: false, pid: None };
    let seen = CompositorState { toplevels: vec![window], ..Default::default() };
    let failed = Reply::Error("the window could not be focused".into());
    for (i, tab) in [None, Some("sound".to_string())].into_iter().enumerate() {
        let later = now + GRACE * (2 + i as u32);
        assert_eq!(center.press(&setup(later), &CenterAsk { tab: tab.clone(), then: None }, Some(&seen)), failed, "{tab:?}");
    }
    assert_eq!(exec.calls().iter().filter(|c| c.starts_with("alpheus-wm")).count(), 2, "both ways tried it");
}
