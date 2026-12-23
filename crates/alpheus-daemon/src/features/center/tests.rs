//! Tests of the managed window's press: what each press does, from what is seen.

use super::*;
use alpheus_common::launcher_ipc::{CenterAsk, CenterThen};
use alpheus_compositor::compositor::{CompositorState, Toplevel};

fn top(selector: &str, class: &str, focused: bool) -> Toplevel {
    Toplevel { selector: selector.into(), class: class.into(), title: "t".into(), workspace: "1".into(), focused, pid: None }
}

fn state(tops: Vec<Toplevel>) -> CompositorState {
    CompositorState { toplevels: tops, ..Default::default() }
}

fn ask(tab: Option<&str>) -> CenterAsk {
    CenterAsk { tab: tab.map(String::from), then: None }
}

fn seen(ours_alive: bool, compositor: Option<&CompositorState>, busy: bool) -> Seen<'_> {
    Seen { ours_alive, ours_pid: None, compositor, busy, young: false }
}

fn top_pid(selector: &str, focused: bool, pid: u32) -> Toplevel {
    Toplevel { pid: Some(pid), ..top(selector, "alpheus", focused) }
}

#[test]
fn no_child_no_window_is_ours() {
    // A window of the same app id the user opened while ours is closed: never focused nor closed.
    let c = state(vec![top("id:7", "alpheus", true), top("id:8", "firefox", false)]);
    assert_eq!(press(&ask(None), &seen(false, Some(&c), false)), Step::Start);
    assert_eq!(press(&ask(Some("network")), &seen(false, Some(&c), true)), Step::Start);
}

#[test]
fn a_child_that_ends_at_once_is_forgotten() {
    // footclient and the like: the started process is gone, so the next press starts again.
    let c = state(vec![top("id:7", "alpheus", true)]);
    assert_eq!(press(&ask(None), &seen(true, Some(&c), false)), Step::Close, "alive: its window is ours");
    assert_eq!(press(&ask(None), &seen(false, Some(&c), false)), Step::Start, "ended: nothing is ours");
}

#[test]
fn no_window_list_opens_a_new_window() {
    assert_eq!(press(&ask(None), &seen(true, None, false)), Step::Start);
    let c = state(vec![top("id:8", "firefox", true)]);
    assert_eq!(press(&ask(None), &seen(true, Some(&c), false)), Step::Start);
}

#[test]
fn an_unfocused_window_comes_to_the_front() {
    let c = state(vec![top("id:7", "alpheus", false), top("id:8", "firefox", true)]);
    assert_eq!(press(&ask(None), &seen(true, Some(&c), false)), Step::Focus { selector: "id:7".into() });
    assert_eq!(press(&ask(None), &seen(true, Some(&c), true)), Step::Focus { selector: "id:7".into() }, "busy does not matter");
}

#[test]
fn a_focused_window_closes() {
    let c = state(vec![top("id:7", "alpheus", true)]);
    assert_eq!(press(&ask(None), &seen(true, Some(&c), false)), Step::Close);
}

#[test]
fn a_busy_focused_window_is_not_closed() {
    let c = state(vec![top("id:7", "alpheus", true)]);
    assert_eq!(press(&ask(None), &seen(true, Some(&c), true)), Step::Nothing);
}

#[test]
fn a_door_asking_for_a_tab_switches_it() {
    let c = state(vec![top("id:7", "alpheus", true)]);
    let step = press(&ask(Some("network")), &seen(true, Some(&c), false));
    assert_eq!(step, Step::FocusAndShow { selector: "id:7".into() });
    let c = state(vec![top("id:7", "alpheus", false)]);
    assert_eq!(press(&ask(Some("network")), &seen(true, Some(&c), true)), Step::FocusAndShow { selector: "id:7".into() });
}

#[test]
fn managed_argv_carries_the_ask() {
    let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(managed_argv(&ask(None), "42-1"), v(&["alpheus", "--managed", "42-1"]));
    assert_eq!(managed_argv(&ask(Some("network")), "42-1"), v(&["alpheus", "--managed", "42-1", "--tab", "network"]));
    let preset = CenterAsk { tab: Some("diagnostics".into()), then: Some(CenterThen::Preset("usb".into())) };
    assert_eq!(managed_argv(&preset, "42-1"), v(&["alpheus", "--managed", "42-1", "--tab", "diagnostics", "--preset", "usb"]));
    let tool = CenterAsk { tab: Some("network".into()), then: Some(CenterThen::Tool("nmtui".into())) };
    assert_eq!(managed_argv(&tool, "42-1"), v(&["alpheus", "--managed", "42-1", "--tab", "network", "--tool", "nmtui"]));
}

#[test]
fn without_pids_the_focused_one_of_two_windows_is_ours() {
    // A compositor that gives no pid: the app id alone, the focused window first.
    let c = state(vec![top("id:7", "alpheus", false), top("id:9", "alpheus", true)]);
    assert_eq!(press(&ask(None), &seen(true, Some(&c), false)), Step::Close);
}

#[test]
fn a_window_with_a_foreign_pid_is_never_ours() {
    // A window of the app id left by a daemon that restarted, focused, and ours, behind it.
    let c = state(vec![top_pid("id:7", false, 100), top_pid("id:9", true, 999)]);
    let ours = |busy| Seen { ours_alive: true, ours_pid: Some(100), compositor: Some(&c), busy, young: false };
    assert_eq!(press(&ask(None), &ours(false)), Step::Focus { selector: "id:7".into() }, "ours is brought up, the foreign one not touched");
    assert_eq!(press(&ask(Some("network")), &ours(false)), Step::FocusAndShow { selector: "id:7".into() });
    let only_foreign = state(vec![top_pid("id:9", true, 999)]);
    let seen = Seen { ours_alive: true, ours_pid: Some(100), compositor: Some(&only_foreign), busy: false, young: false };
    assert_eq!(press(&ask(None), &seen), Step::Start, "a focused foreign window is not closed");
    let c = state(vec![top_pid("id:7", true, 100), top_pid("id:9", false, 999)]);
    let seen = Seen { ours_alive: true, ours_pid: Some(100), compositor: Some(&c), busy: false, young: false };
    assert_eq!(press(&ask(None), &seen), Step::Close, "ours focused: closed");
}

#[test]
fn a_known_pid_with_no_window_of_ours_starts_a_new_one() {
    // Pids given, but none is ours: never the app id alone.
    let c = state(vec![top_pid("id:9", false, 999)]);
    let seen = Seen { ours_alive: true, ours_pid: None, compositor: Some(&c), busy: false, young: false };
    assert_eq!(press(&ask(None), &seen), Step::Start);
}

#[test]
fn a_young_child_with_no_window_yet_waits() {
    let c = state(vec![]);
    let young = Seen { ours_alive: true, ours_pid: None, compositor: Some(&c), busy: false, young: true };
    assert_eq!(press(&ask(None), &young), Step::Wait);
    assert_eq!(press(&ask(Some("sound")), &young), Step::Show);
    // Once its window is listed, a young child is pressed like any other.
    let c = state(vec![top("id:7", "alpheus", true)]);
    let listed = Seen { compositor: Some(&c), ..young };
    assert_eq!(press(&ask(None), &listed), Step::Close);
}

// The glue: `Center` over a `FakeExecutor` whose children the test ends.

use crate::shell::run::Spawner;
use alpheus_common::center_control::{self, Busy, Server, Show};
use alpheus_common::config::terminals::TermColors;
use alpheus_common::exec::fake::FakeExecutor;
use alpheus_common::launcher_ipc::Reply;
use alpheus_common::temp_path::TempPath;
use alpheus_common::theme::Rgb;

struct Rig {
    exec: FakeExecutor,
    dir: TempPath,
    center: Center,
    spawner: Spawner,
    now: std::time::Instant,
}

impl Rig {
    fn new(name: &str, spawner: Spawner) -> Rig {
        let exec = FakeExecutor::new();
        exec.watch_ok(if spawner == Spawner::SystemdScope { "systemd-run" } else { "foot" }, None);
        exec.ok("alpheus-wm focus-window id:7", "");
        Rig { exec, dir: TempPath::dir(name), center: Center::new(), spawner, now: std::time::Instant::now() }
    }

    /// A press a while after the last one (the terminal started is old by then).
    fn press(&mut self, ask: &CenterAsk, compositor: Option<&CompositorState>) -> Reply {
        self.now += GRACE * 2;
        self.press_now(ask, compositor)
    }

    /// A press at once after the last one.
    fn press_now(&mut self, ask: &CenterAsk, compositor: Option<&CompositorState>) -> Reply {
        let terminal = ["foot", "-e"].map(String::from);
        let focus = ["alpheus-wm", "focus-window", "{window}"].map(String::from);
        let colors = Some(TermColors { background: Rgb(1, 2, 3), foreground: Rgb(4, 5, 6), selection: Rgb(7, 8, 9) });
        let setup =
            Setup { exec: &self.exec, dir: &self.dir, spawner: self.spawner, terminal: &terminal, focus: &focus, colors, now: self.now };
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
    assert!(center_control::token_ok(&token), "{token}");
    assert!(line.ends_with(&format!(" -e alpheus --managed {token}")), "{line}");
    assert!(rig.center.exit_fd_to_watch().is_none(), "the fake gives no descriptor, nothing to watch");
}

#[test]
fn a_press_with_no_terminal_that_starts_is_an_error() {
    let mut rig = Rig::new("center-fails", Spawner::Detached);
    rig.exec.watch_err("foot", alpheus_common::exec::ExecError::NotFound);
    assert_eq!(rig.press(&ask(None), None), Reply::Error("the terminal could not start".into()));
    assert!(rig.center.exit_fd_to_watch().is_none());
    assert_eq!(rig.exec.children().len(), 0);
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
    let (sock, busy) = (center_control::socket_path(&rig.dir, &token), center_control::busy_path(&rig.dir, &token));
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
    let files = (center_control::socket_path(&rig.dir, &old), center_control::busy_path(&rig.dir, &old));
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
