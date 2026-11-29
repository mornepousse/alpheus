use super::*;
use alpheus_center::app::action::{Command, Tab};
use alpheus_center::app::keymap::Keymap;
use alpheus_center::app::run::{Flow, Front, turn};
use alpheus_center::app::worker::{Request as Work, Update};
use alpheus_center::backends::Displays;
use alpheus_center::config::Config;
use alpheus_center::diagnostics::query::Preset;
use alpheus_center::displays::Step;
use alpheus_center::displays::testing;
use alpheus_center::displays::wire::{Snapshot, Status, TrialState};
use alpheus_center::exec::ExecError;
use alpheus_center::exec::fake::{FakeChild, FakeExecutor};
use alpheus_center::theme::Theme;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::io;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

fn app(tab: Tab) -> App {
    App::with_tab(Config::default(), Theme::default(), Keymap::default(), tab, Instant::now())
}

fn now() -> Instant {
    Instant::now()
}

/// What happened to the screen, in order.
#[derive(Default)]
struct Events(Vec<&'static str>);

impl Screen for Events {
    fn hide(&mut self) {
        self.0.push("hide");
    }
    fn show(&mut self) {
        self.0.push("show");
    }
    fn watch(&mut self, _: OwnedFd) {
        self.0.push("watch");
    }
    fn unwatch(&mut self) {
        self.0.push("unwatch");
    }
}

fn terminals() -> Terminals {
    Terminals { terminal: vec!["foot".into(), "-e".into()], terminal_hold: vec!["foot".into(), "--hold".into(), "-e".into()] }
}

fn hand() -> (Handovers, Arc<FakeExecutor>) {
    let fake = Arc::new(FakeExecutor::new());
    fake.watch_ok("foot", None);
    fake.exit_fds(true);
    (Handovers::new(terminals(), fake.clone(), None), fake)
}

fn open_mixer(a: &mut App) {
    a.run_command(Command::Open(External::Mixer), now());
}

fn unit() -> HandOver {
    HandOver::Unit((UnitAction::Restart, "x.service".to_string()))
}

#[test]
fn a_tool_runs_in_the_configured_terminal() {
    let (mut h, fake) = hand();
    let mut a = app(Tab::Sound);
    let mut s = Events::default();
    assert!(!h.tools(&mut a, &mut s, now()), "nothing asked, nothing done");
    open_mixer(&mut a);
    assert!(h.tools(&mut a, &mut s, now()));
    assert_eq!(fake.children()[0].line(), "foot -e wiremix");
    assert_eq!(s.0, ["watch", "hide"], "the box goes while the terminal runs");
    assert!(h.hidden());
    // The terminal wrapper comes from launcher.toml, not from a constant.
    let t = Terminals { terminal: vec!["kitty".into(), "--".into()], terminal_hold: vec!["kitty".into()] };
    assert_eq!(argv(&HandOver::Tool(External::Network), &a, &t), ["kitty", "--", "nmtui"]);
}

#[test]
fn a_unit_action_runs_in_terminal_hold() {
    let (mut h, fake) = hand();
    let mut a = app(Tab::Diagnostics);
    let mut s = Events::default();
    h.start(unit(), &mut a, &mut s, now());
    assert_eq!(fake.children()[0].line(), "foot --hold -e systemctl restart -- x.service");
    assert_eq!(s.0, ["watch", "hide"]);
}

#[test]
fn a_terminal_that_fails_to_start_toasts_and_keeps_the_box() {
    let fake = Arc::new(FakeExecutor::new());
    fake.watch_err("foot", ExecError::NotFound);
    let mut h = Handovers::new(terminals(), fake.clone(), None);
    let mut a = app(Tab::Sound);
    let mut s = Events::default();
    open_mixer(&mut a);
    assert!(h.tools(&mut a, &mut s, now()));
    assert!(s.0.is_empty(), "the box is never hidden: {:?}", s.0);
    assert!(!h.hidden());
    let toast = a.toasts.last().expect("a toast");
    assert!(toast.error && toast.text.starts_with("Per-app mixer: "), "{}", toast.text);
    assert!(!toast.text.contains("foot") && !toast.text.contains("wiremix"), "a fixed sentence: {}", toast.text);
    assert_eq!(a.take_external(), None, "the request is spent");
    // The same for a unit action.
    h.start(unit(), &mut a, &mut s, now());
    assert!(a.toasts.last().unwrap().error);
    assert!(s.0.is_empty());
}

#[test]
fn a_terminal_whose_end_cannot_be_watched_is_a_failed_start() {
    // The pidfd could not be duplicated (EMFILE): nothing would wake the hidden box when the
    // terminal ends, so it is never hidden.
    let (mut h, fake) = hand();
    fake.exit_fds(false);
    let mut a = app(Tab::Sound);
    let mut s = Events::default();
    open_mixer(&mut a);
    assert!(h.tools(&mut a, &mut s, now()));
    assert!(s.0.is_empty(), "the box is never hidden: {:?}", s.0);
    assert!(!h.hidden());
    assert!(a.toasts.last().expect("a toast").error);
    assert_eq!(a.take_external(), None, "the request is spent");
    assert!(fake.children()[0].killed(), "the terminal nobody can wait for is not left running");
}

#[test]
fn the_tool_s_exit_re_reads_the_tab() {
    let (mut h, fake) = hand();
    let mut a = app(Tab::Sound);
    let mut s = Events::default();
    open_mixer(&mut a);
    h.tools(&mut a, &mut s, now());
    a.take_requests();
    assert!(!h.tools(&mut a, &mut s, now()), "still running: nothing to do");
    assert!(a.take_requests().is_empty() && s.0 == ["watch", "hide"]);
    fake.children()[0].end(Some(0));
    assert!(h.tools(&mut a, &mut s, now()));
    assert_eq!(s.0, ["watch", "hide", "unwatch", "show"], "the box comes back");
    assert!(!h.hidden());
    assert_eq!(a.tab, Tab::Sound, "on the same tab");
    assert!(!a.take_requests().is_empty(), "the tab is read again");
    assert!(a.toasts.is_empty(), "a tool that ended well says nothing");
    assert!(!h.tools(&mut a, &mut s, now()), "and nothing is left to do");
}

/// While the terminal runs and the box is hidden the tab is not polled; shown again it is.
#[test]
fn a_hidden_box_does_not_poll_its_tab() {
    let (mut h, _fake) = hand();
    let mut a = app(Tab::Sound);
    let mut s = Events::default();
    open_mixer(&mut a);
    h.tools(&mut a, &mut s, now());
    a.take_requests();
    for secs in [3, 30, 300] {
        a.on_tick(now() + std::time::Duration::from_secs(secs));
    }
    assert!(a.take_requests().is_empty(), "hidden: nothing read");
    h.request(Request::Toggle, &mut a, &mut s, now());
    a.on_tick(now() + std::time::Duration::from_secs(301));
    assert!(!a.take_requests().is_empty(), "shown again: the tab is read on its period");
}

#[test]
fn a_unit_s_terminal_that_ends_refreshes_without_a_toast() {
    let (mut h, fake) = hand();
    let mut a = app(Tab::Diagnostics);
    let mut s = Events::default();
    h.start(unit(), &mut a, &mut s, now());
    a.take_requests();
    fake.children()[0].end(Some(1)); // `systemctl`'s status is not known through the terminal
    assert!(h.tools(&mut a, &mut s, now()));
    assert!(a.toasts.is_empty() && a.status.error.is_none(), "no verdict");
    assert!(!a.take_requests().is_empty(), "the tab is read again");
}

#[test]
fn a_second_tool_waits_for_the_first() {
    let (mut h, fake) = hand();
    let mut a = app(Tab::Sound);
    let mut s = Events::default();
    open_mixer(&mut a);
    h.tools(&mut a, &mut s, now());
    a.run_command(Command::Open(External::Network), now());
    assert!(!h.tools(&mut a, &mut s, now()), "the second request waits in the app's slot");
    assert_eq!(fake.children().len(), 1);
    fake.children()[0].end(Some(0));
    assert!(h.tools(&mut a, &mut s, now()), "the first one ends");
    assert!(h.tools(&mut a, &mut s, now()), "then the second starts");
    assert_eq!(fake.children()[1].line(), "foot -e nmtui");
}

#[test]
fn super_a_while_hidden_shows_the_box_and_leaves_the_tool() {
    let (mut h, fake) = hand();
    let mut a = app(Tab::Sound);
    let mut s = Events::default();
    open_mixer(&mut a);
    h.tools(&mut a, &mut s, now());
    h.request(Request::Toggle, &mut a, &mut s, now());
    assert_eq!(s.0, ["watch", "hide", "show"]);
    assert!(!h.hidden() && !a.should_quit, "a toggle while hidden shows, it does not close");
    let child: FakeChild = fake.children()[0].clone();
    assert!(!child.killed() && child.interrupts() == 0, "the tool keeps running");
    // Visible again: a toggle closes, as ever.
    h.request(Request::Toggle, &mut a, &mut s, now());
    assert!(a.should_quit);
    // The tool ends later with the box shown: the tab is read again, the box is not created twice.
    let (mut h, fake) = hand();
    let mut a = app(Tab::Sound);
    let mut s = Events::default();
    open_mixer(&mut a);
    h.tools(&mut a, &mut s, now());
    h.request(Request::Toggle, &mut a, &mut s, now());
    a.take_requests();
    fake.children()[0].end(Some(0));
    assert!(h.tools(&mut a, &mut s, now()));
    assert_eq!(s.0, ["watch", "hide", "show", "unwatch"]);
    assert!(!a.take_requests().is_empty());
}

#[test]
fn a_tab_request_while_hidden_shows_the_box_on_that_tab() {
    let (mut h, _fake) = hand();
    let mut a = app(Tab::Sound);
    let mut s = Events::default();
    open_mixer(&mut a);
    h.tools(&mut a, &mut s, now());
    h.request(Request::Show { tab: Tab::Network, preset: None }, &mut a, &mut s, now());
    assert_eq!(s.0, ["watch", "hide", "show"]);
    assert_eq!(a.tab, Tab::Network);
}

#[test]
fn a_switch_request_goes_to_the_tab_and_keeps_the_box() {
    let (mut h, _fake) = hand();
    let mut s = Events::default();
    let mut a = app(Tab::Home);
    h.request(Request::Show { tab: Tab::Sound, preset: None }, &mut a, &mut s, now());
    assert_eq!(a.tab, Tab::Sound);
    assert!(!a.should_quit && s.0.is_empty(), "the box was there: nothing is created");
    // With a preset: the Diag tab opens it, as the start does.
    let mut b = app(Tab::Home);
    h.request(Request::Show { tab: Tab::Diagnostics, preset: Some(Preset::Usb) }, &mut b, &mut s, now());
    let mut c = app(Tab::Diagnostics);
    open_preset(&mut c, Preset::Usb);
    assert_eq!((b.tab, b.diag.view.clone()), (c.tab, c.diag.view.clone()), "the view the start opens");
}

#[test]
fn a_close_request_quits() {
    let (mut h, _fake) = hand();
    let mut a = app(Tab::Sound);
    h.request(Request::Toggle, &mut a, &mut Events::default(), now());
    assert!(a.should_quit);
}

/// The displays the close reverts a trial on.
#[derive(Default)]
struct Displays_(Mutex<Vec<&'static str>>);

impl Displays for Displays_ {
    fn snapshot(&self) -> Result<Snapshot, String> {
        Err("none".into())
    }
    fn try_(&self, _: &[Step]) -> Result<(), String> {
        Ok(())
    }
    fn keep(&self) -> Result<(), String> {
        self.0.lock().unwrap().push("keep");
        Ok(())
    }
    fn revert(&self) -> Result<(), String> {
        self.0.lock().unwrap().push("revert");
        Ok(())
    }
}

/// A front that is the hand-overs and nothing else; `closing` is counted.
struct Hidden {
    hand: Handovers,
    screen: Events,
    closings: usize,
}

impl Front for Hidden {
    fn draw(&mut self, _: &App) -> io::Result<()> {
        Ok(())
    }
    fn tools(&mut self, app: &mut App) -> io::Result<bool> {
        Ok(self.hand.tools(app, &mut self.screen, now()))
    }
    fn wait(&mut self, _: &mut App) -> io::Result<()> {
        Ok(())
    }
    fn closing(&mut self) {
        self.closings += 1;
        self.hand.closing();
    }
}

/// A display trial waiting for Keep: Space on an output of the Displays tab, the worker's answer to
/// the try delivered (so a close has nothing to wait for).
fn open_trial(a: &mut App) {
    a.go_tab(Tab::Displays, now());
    a.on_update(Update::Displays(Ok(Snapshot { status: Status::Ready, outputs: testing::machine(), trial: TrialState::None })), now());
    let space = KeyEvent::new(KeyCode::Char(' '), KeyModifiers::NONE);
    for _ in 0..8 {
        if a.trial_open() {
            break;
        }
        a.on_key(space, now());
        a.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE), now());
    }
    assert!(a.trial_open(), "a trial is open");
    for r in a.take_requests() {
        if let Work::Do(op) = r {
            a.on_update(Update::Done(op, Ok(())), now());
        }
    }
    assert!(a.trial_open(), "and the trial still waits for Keep");
}

/// A stop (SIGTERM, logout) while the tool's terminal is open and the box hidden runs the same
/// close as any other: the front is told once, the queued requests are sent, the trial is reverted.
#[test]
fn a_stop_while_hidden_runs_the_same_close() {
    let (hand, _fake) = hand();
    let mut front = Hidden { hand, screen: Events::default(), closings: 0 };
    let mut a = app(Tab::Sound);
    open_mixer(&mut a);
    let (tx, sent) = std::sync::mpsc::channel::<Work>();
    let (_up, rx) = std::sync::mpsc::channel::<Update>();
    let displays = Displays_::default();
    let never = AtomicBool::new(false);
    assert_eq!(turn(&mut front, &mut a, &never, &tx, &rx, &displays).unwrap(), Flow::Continue);
    assert!(front.hand.hidden(), "the tool runs and the box is hidden");
    open_trial(&mut a);
    let stop = AtomicBool::new(true);
    assert_eq!(turn(&mut front, &mut a, &stop, &tx, &rx, &displays).unwrap(), Flow::Done);
    assert_eq!(front.closings, 1, "the same close, once");
    assert_eq!(*displays.0.lock().unwrap(), ["revert"], "the trial is reverted");
    assert!(a.take_requests().is_empty(), "what was queued went to the worker");
    assert!(sent.try_iter().count() > 0);
}

/// A displays fake whose revert, the first thing the close does after the front is told, is a new
/// start: the instance must already be free, or that start would be a request to this one.
struct StartsDuringRevert {
    dir: std::path::PathBuf,
    got: Mutex<Option<&'static str>>,
    kept: Mutex<Option<Owner>>,
}

impl Displays for StartsDuringRevert {
    fn snapshot(&self) -> Result<Snapshot, String> {
        Err("none".into())
    }
    fn try_(&self, _: &[Step]) -> Result<(), String> {
        Ok(())
    }
    fn keep(&self) -> Result<(), String> {
        Ok(())
    }
    fn revert(&self) -> Result<(), String> {
        use crate::instance::{Claim, Request as Ask, claim};
        *self.got.lock().unwrap() = Some(match claim(&self.dir, &Ask::Toggle) {
            Ok(Claim::First(owner)) => {
                *self.kept.lock().unwrap() = Some(owner);
                "first"
            }
            Ok(Claim::Sent) => "sent",
            Err(_) => "error",
        });
        Ok(())
    }
}

/// Carry-over of the Task 12 review: the instance is dropped first when the close begins, so a
/// Super+A during the up-to-two-second close starts a fresh surface instead of hanging on this one.
#[test]
fn the_instance_is_free_before_the_close_acts() {
    use crate::instance::{Claim, Request as Ask, claim};
    let dir = std::env::temp_dir().join(format!("alpheus-handover-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let Ok(Claim::First(owner)) = claim(&dir, &Ask::Toggle) else { panic!("expected to own the surface") };
    let fake = Arc::new(FakeExecutor::new());
    let hand = Handovers::new(terminals(), fake, Some(owner));
    let mut front = Hidden { hand, screen: Events::default(), closings: 0 };
    let mut a = app(Tab::Sound);
    open_trial(&mut a);
    let (tx, rx_work) = std::sync::mpsc::channel::<Work>();
    let (_up, rx) = std::sync::mpsc::channel::<Update>();
    let displays = StartsDuringRevert { dir: dir.clone(), got: Mutex::new(None), kept: Mutex::new(None) };
    let stop = AtomicBool::new(true);
    assert_eq!(turn(&mut front, &mut a, &stop, &tx, &rx, &displays).unwrap(), Flow::Done);
    drop(rx_work);
    assert_eq!(*displays.got.lock().unwrap(), Some("first"), "a start during the close owns the surface");
    drop(displays);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The owner's decision: the tool survives the box. Closing while the terminal runs lets it go, with
/// no signal and no kill, and a surface dropped any other way does the same.
#[test]
fn closing_releases_the_running_terminal_without_a_signal() {
    let (mut h, fake) = hand();
    let mut a = app(Tab::Sound);
    let mut s = Events::default();
    open_mixer(&mut a);
    h.tools(&mut a, &mut s, now());
    let child = fake.children()[0].clone();
    assert!(!child.released());
    h.closing();
    assert!(child.released(), "let go");
    assert!(!child.killed() && child.interrupts() == 0, "never killed nor interrupted");
    drop(h);
    assert!(!child.killed());
    // A drop without a close (an error path) leaves it as well.
    let (mut h, fake) = hand();
    open_mixer(&mut a);
    h.tools(&mut a, &mut s, now());
    drop(h);
    assert!(fake.children()[0].released() && !fake.children()[0].killed());
}
