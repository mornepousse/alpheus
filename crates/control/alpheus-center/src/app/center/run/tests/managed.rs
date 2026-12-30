use crate::app::center::App;
use crate::app::center::run::control::{Control, while_busy};
use crate::app::center::run::front::Front;
use crate::app::center::run::managed::{Then, apply, run_loop};
use crate::app::center::testing::ready_app;
use crate::run::tools::hand_over::open;
use crate::run::tools::launcher::Launcher;
use crate::run::tools::screen::Screen;
use crate::state::intent::external::External;
use crate::state::tab::Tab;
use alpheus_common::exec::argv::Argv;
use alpheus_common::temp_path::TempPath;
use alpheus_ipc::center_control::{self, show::Show};
use alpheus_ipc::diagnostics::query::preset::Preset;
use alpheus_ipc::launcher_ipc::verbs::center::then::CenterThen;
use std::cell::RefCell;
use std::io;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

fn show(tab: &str, then: Option<CenterThen>) -> Show {
    Show { tab: tab.into(), then }
}

#[test]
fn show_switches_tab_and_opens_the_preset() {
    let mut a = ready_app();
    a.show(Tab::Home, Some(Then::Preset(Preset::Usb)), Instant::now());
    assert_eq!(a.tab, Tab::Diagnostics);
    let crate::app::center::tabs::diagnostics::view::View::Journal(j) = &a.diag.view else { panic!("the journal is open") };
    assert_eq!(j.query.preset, Preset::Usb);
    a.show(Tab::Sound, None, Instant::now());
    assert_eq!(a.tab, Tab::Sound);
}

#[test]
fn a_settings_page_rides_on_the_tab_word() {
    use alpheus_common::settings::keys::page::Page;
    let mut a = ready_app();
    apply(&mut a, &show("settings/notifications", None), Instant::now());
    assert_eq!((a.tab, a.settings.page), (Tab::Settings, Page::Notifications));
    apply(&mut a, &show("settings/nonsense", None), Instant::now());
    assert_eq!(a.tab, Tab::Settings, "an unknown page leaves the page where it was");
    apply(&mut a, &show("sound/notifications", None), Instant::now());
    assert_eq!((a.tab, a.settings.page), (Tab::Sound, Page::Notifications), "only Settings has pages");
}

#[test]
fn show_with_a_tool_queues_it_in_the_external_slot() {
    let mut a = ready_app();
    a.show(Tab::Home, Some(Then::Tool(External::Network)), Instant::now());
    assert_eq!(a.tab, Tab::Network);
    assert_eq!(a.take_external(), Some(External::Network));
    assert_eq!(a.take_external(), None);
}

#[test]
fn an_unknown_word_changes_nothing() {
    let mut a = ready_app();
    let before = a.tab;
    apply(&mut a, &show("weather", None), Instant::now());
    apply(&mut a, &show("weather", Some(CenterThen::Preset("weather".into()))), Instant::now());
    apply(&mut a, &show("weather", Some(CenterThen::Tool("weather".into()))), Instant::now());
    assert_eq!((a.tab, a.take_external()), (before, None));
    // A known tab with an unknown tool still switches the tab.
    apply(&mut a, &show("sound", Some(CenterThen::Tool("weather".into()))), Instant::now());
    assert_eq!((a.tab, a.take_external()), (Tab::Sound, None));
}

#[test]
fn a_preset_word_opens_its_journal() {
    let mut a = ready_app();
    apply(&mut a, &show("diagnostics", Some(CenterThen::Preset("oom".into()))), Instant::now());
    let crate::app::center::tabs::diagnostics::view::View::Journal(j) = &a.diag.view else { panic!("the journal is open") };
    assert_eq!(j.query.preset, Preset::OutOfMemory);
}

#[test]
fn a_known_tool_with_an_unknown_tab_still_runs() {
    let mut a = ready_app();
    apply(&mut a, &show("weather", Some(CenterThen::Tool("mixer".into()))), Instant::now());
    assert_eq!((a.tab, a.take_external()), (Tab::Sound, Some(External::Mixer)));
}

#[test]
fn a_request_on_the_socket_is_applied_by_serve() {
    let dir = TempPath::dir("managed-serve");
    let control = Control::bind(&dir, "7-1").unwrap();
    let mut a = ready_app();
    assert!(center_control::send::send(&dir, "7-1", &show("bluetooth", None)));
    control.serve(&mut a, Instant::now());
    assert_eq!(a.tab, Tab::Bluetooth);
}

/// What a front was asked, in order; it quits at its first wait.
struct Probe(Rc<RefCell<Vec<&'static str>>>);

impl Front for Probe {
    fn draw(&mut self, _: &App) -> io::Result<()> {
        self.0.borrow_mut().push("draw");
        Ok(())
    }
    fn tools(&mut self, app: &mut App) -> io::Result<bool> {
        self.0.borrow_mut().push("tools");
        Ok(app.take_external().is_some())
    }
    fn wait(&mut self, app: &mut App, _: std::time::Duration) -> io::Result<bool> {
        app.should_quit = true;
        Ok(false)
    }
}

#[test]
fn a_start_tool_runs_before_the_first_draw() {
    use crate::app::center::testing::FakeDisplays;
    use std::sync::mpsc::channel;
    let run = |tool: Option<External>| {
        let log = Rc::default();
        let (tx, _sent) = channel();
        let (_up, rx) = channel();
        let mut a = ready_app();
        let stop = AtomicBool::new(false);
        run_loop(&mut Probe(Rc::clone(&log)), &mut a, tool, &stop, &tx, &rx, &FakeDisplays::default()).unwrap();
        let seen = log.borrow().clone();
        (seen, a.tab)
    };
    for (tool, tab) in [(External::Mixer, Tab::Sound), (External::Network, Tab::Network), (External::Bluetooth, Tab::Bluetooth)] {
        let (seen, at) = run(Some(tool));
        assert_eq!(seen[..2], ["tools", "draw"], "{tool:?}: {seen:?}");
        assert_eq!(at, tab);
    }
    assert_eq!(run(None).0[0], "draw", "no tool, the first thing is the draw");
}

struct NoScreen;

impl Screen for NoScreen {
    fn suspend(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn resume(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn say(&mut self, _: &str) -> io::Result<()> {
        Ok(())
    }
    fn wait_enter(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Reads the busy lock from inside the run, as the daemon would.
struct Spy<'a> {
    dir: &'a Path,
    token: &'a str,
    seen: Option<bool>,
}

impl Launcher for Spy<'_> {
    fn run(&mut self, _: &Argv) -> Result<(), String> {
        self.seen = Some(center_control::busy::is_busy(self.dir, self.token));
        Ok(())
    }
}

#[test]
fn the_busy_lock_is_held_only_while_a_tool_runs() {
    let dir = TempPath::dir("managed-busy");
    let control = Control::bind(&dir, "7-2").unwrap();
    let mut spy = Spy { dir: &dir, token: "7-2", seen: None };
    assert!(!center_control::busy::is_busy(&dir, "7-2"), "free before");
    while_busy(Some(&control), || open(&mut NoScreen, &mut spy, &Argv::fixed(&["tool"]))).unwrap();
    assert_eq!(spy.seen, Some(true), "held while the tool runs");
    assert!(!center_control::busy::is_busy(&dir, "7-2"), "free after");
    // A window nobody manages holds nothing.
    let mut spy = Spy { dir: &dir, token: "7-2", seen: None };
    while_busy(None, || open(&mut NoScreen, &mut spy, &Argv::fixed(&["tool"]))).unwrap();
    assert_eq!(spy.seen, Some(false));
}
