//! What a key takes off the screen is redrawn, even when the key does nothing else.

use crate::state::launcher::*;
use std::time::Instant;

#[test]
fn a_key_that_only_ends_the_kill_question_redraws() {
    let row = ProcRow { pid: 200, start: 2000, name: "editor".into(), cmdline: "editor".into(), rss_kb: 900, cpu_pct: None };
    let mut l = Launcher::for_processes(LauncherConfig::default(), vec![row]);
    l.set_now(Instant::now());
    l.key(Key::CtrlEnter);
    assert!(l.proc_ask.is_some(), "asked");
    assert_eq!(l.key(Key::CtrlK), Outcome::Redraw, "the question leaves the screen");
    assert_eq!(l.key(Key::CtrlK), Outcome::Nothing, "and there is nothing left to cancel");
}
