//! Tests of the hand-over (`run/tools/hand_over.rs`): the order of suspend, run and resume with a fake
//! screen and launcher.

use crate::run::tools::hand_over::{open, open_noticed};
use crate::run::tools::launcher::Launcher;
use crate::run::tools::screen::Screen;
use std::cell::RefCell;
use std::io;
use std::rc::Rc;

type Log = Rc<RefCell<Vec<String>>>;

struct FakeScreen {
    log: Log,
    fail_suspend: bool,
}
impl Screen for FakeScreen {
    fn suspend(&mut self) -> io::Result<()> {
        self.log.borrow_mut().push("leave screen".into());
        if self.fail_suspend { Err(io::Error::other("tty")) } else { Ok(()) }
    }
    fn resume(&mut self) -> io::Result<()> {
        self.log.borrow_mut().push("restore screen".into());
        Ok(())
    }
    fn say(&mut self, line: &str) -> io::Result<()> {
        self.log.borrow_mut().push(format!("say {line}"));
        Ok(())
    }
    fn wait_enter(&mut self) -> io::Result<()> {
        self.log.borrow_mut().push("wait enter".into());
        Ok(())
    }
}

struct FakeLauncher {
    log: Log,
    result: Result<(), String>,
}
impl Launcher for FakeLauncher {
    fn run(&mut self, argv: &[String]) -> Result<(), String> {
        self.log.borrow_mut().push(format!("run {}", argv.join(" ")));
        self.result.clone()
    }
}

fn fakes(fail_suspend: bool, result: Result<(), String>) -> (Log, FakeScreen, FakeLauncher) {
    let log: Log = Rc::default();
    (log.clone(), FakeScreen { log: log.clone(), fail_suspend }, FakeLauncher { log, result })
}

pub(super) fn argv(s: &str) -> Vec<String> {
    s.split(' ').map(String::from).collect()
}

#[test]
fn leave_run_restore_sequence() {
    let (log, mut s, mut l) = fakes(false, Ok(()));
    assert_eq!(open(&mut s, &mut l, &argv("wiremix")), Ok(()));
    assert_eq!(*log.borrow(), vec!["leave screen", "run wiremix", "restore screen"], "an interactive tool comes back at once");
}

#[test]
fn the_screen_comes_back_even_if_the_tool_fails() {
    let (log, mut s, mut l) = fakes(false, Err("wiremix not found".into()));
    assert_eq!(open(&mut s, &mut l, &argv("wiremix")), Err("wiremix not found".into()));
    assert_eq!(log.borrow().last().unwrap(), "restore screen");
}

#[test]
fn nothing_runs_if_the_terminal_does_not_free_up() {
    let (log, mut s, mut l) = fakes(true, Ok(()));
    assert!(open(&mut s, &mut l, &argv("nmtui")).unwrap_err().contains("could not give up the terminal"));
    assert_eq!(*log.borrow(), vec!["leave screen"]);
}

#[test]
fn an_empty_command_is_refused() {
    let (log, mut s, mut l) = fakes(false, Ok(()));
    assert!(open(&mut s, &mut l, &[]).is_err());
    assert!(log.borrow().is_empty());
}

#[test]
fn a_noticed_run_says_what_it_runs_before_running_it() {
    let (log, mut s, mut l) = fakes(false, Ok(()));
    let r = open_noticed(
        &mut s,
        &mut l,
        &argv("systemctl restart -- mnt-data.mount"),
        "Running systemctl restart -- mnt-data.mount (Ctrl+C stops waiting)",
    );
    assert_eq!(r, Ok(()));
    assert_eq!(
        *log.borrow(),
        vec![
            "leave screen",
            "say Running systemctl restart -- mnt-data.mount (Ctrl+C stops waiting)",
            "run systemctl restart -- mnt-data.mount",
            "say Done. Press Enter to go back to alpheus.",
            "wait enter",
            "restore screen"
        ]
    );
}

#[test]
fn a_failed_noticed_run_waits_for_enter_before_the_screen_comes_back() {
    let (log, mut s, mut l) = fakes(false, Err("systemctl exited with an error (exit status: 1)".into()));
    let r = open_noticed(&mut s, &mut l, &argv("systemctl restart -- a.service"), "Running");
    assert_eq!(r, Err("systemctl exited with an error (exit status: 1)".into()));
    let log = log.borrow();
    let n = log.len();
    assert_eq!(log[n - 1], "restore screen");
    assert_eq!(log[n - 2], "wait enter");
    assert!(log[n - 3].starts_with("say ") && log[n - 3].contains("exited with an error") && log[n - 3].contains("Enter"), "{log:?}");
}

#[test]
fn a_unit_action_waits_for_enter_after_success() {
    let (log, mut s, mut l) = fakes(false, Ok(()));
    let r = open_noticed(&mut s, &mut l, &argv("systemctl restart -- a.service"), "Running");
    assert_eq!(r, Ok(()));
    assert_eq!(
        *log.borrow(),
        vec![
            "leave screen",
            "say Running",
            "run systemctl restart -- a.service",
            "say Done. Press Enter to go back to alpheus.",
            "wait enter",
            "restore screen"
        ]
    );
}
