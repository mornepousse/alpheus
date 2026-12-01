//! The kill list's tests: the question, the signal, the selection that follows a pid.

use super::super::tests::{set_at, typed};
use super::*;
use std::time::{Duration, Instant};

// --- the kill list ---

fn proc_row(pid: i32, name: &str, rss_kb: u64) -> ProcRow {
    ProcRow {
        pid,
        start: u64::from(pid.unsigned_abs()) * 10,
        name: name.into(),
        cmdline: format!("/usr/bin/{name} --flag"),
        rss_kb,
        cpu_pct: None,
    }
}

fn kill_list() -> Launcher {
    Launcher::for_processes(
        LauncherConfig::default(),
        vec![proc_row(200, "firefox", 900), proc_row(201, "editor", 500), proc_row(202, "sleep", 100)],
    )
}

fn selected_pid(l: &Launcher) -> Option<i32> {
    match l.selected_hit()?.source {
        Source::Proc(i) => Some(l.procs[i].pid),
        _ => None,
    }
}

#[test]
fn the_kill_list_lists_every_row_in_order_and_filters_by_the_query() {
    let mut l = kill_list();
    assert_eq!(l.mode, Mode::Processes);
    assert!(l.is_bare(), "no modes row, no preview");
    assert_eq!(l.results.len(), 3);
    typed(&mut l, "edit");
    assert_eq!(selected_pid(&l), Some(201));
    assert_eq!(l.results.len(), 1);
}

#[test]
fn enter_asks_the_selected_process_to_quit() {
    let mut l = kill_list();
    l.key(Key::Down);
    assert_eq!(l.key(Key::Enter), Outcome::Signal { pid: 201, start: 2010, sig: Sig::Term });
}

#[test]
fn ctrl_enter_asks_and_a_second_enter_after_0_4_s_kills() {
    let mut l = kill_list();
    let t = Instant::now();
    l.set_now(t);
    assert_eq!(l.key(Key::CtrlEnter), Outcome::Asked, "Ctrl+Enter only asks");
    assert!(l.proc_question(), "the box shows the question");
    l.set_now(t + Duration::from_millis(200));
    assert_eq!(l.key(Key::Enter), Outcome::Nothing, "too soon: a double press is not a yes");
    assert!(l.proc_question());
    l.set_now(t + Duration::from_millis(500));
    assert_eq!(l.key(Key::Enter), Outcome::Signal { pid: 200, start: 2000, sig: Sig::Kill });
    assert!(!l.proc_question());
}

/// After Ctrl+Enter's question: a second Ctrl+Enter inside the window never confirms nor restarts
/// it; an Enter once the three seconds are over (the timer has not fired yet) is no answer to it,
/// it only asks the process to quit.
#[test]
fn a_question_is_not_confirmed_by_its_own_key_nor_after_it_ran_out() {
    let term = Outcome::Signal { pid: 200, start: 2000, sig: Sig::Term };
    for (key, secs, expected, asking) in [(Key::CtrlEnter, 1, Outcome::Nothing, true), (Key::Enter, 4, term, false)] {
        let mut l = kill_list();
        let t = Instant::now();
        l.set_now(t);
        l.key(Key::CtrlEnter);
        l.set_now(t + Duration::from_secs(secs));
        assert_eq!(l.key(key), expected, "{key:?} after {secs} s");
        assert_eq!(l.proc_question(), asking, "{key:?} after {secs} s");
    }
}

#[test]
fn the_question_is_for_one_process() {
    let mut l = kill_list();
    let t = Instant::now();
    l.set_now(t);
    l.key(Key::CtrlEnter);
    // Another key cancels it (the row is redrawn), here a move to the next row.
    assert_eq!(l.key(Key::Down), Outcome::Redraw);
    assert!(!l.proc_question());
    l.set_now(t + Duration::from_millis(600));
    assert_eq!(l.key(Key::Enter), Outcome::Signal { pid: 201, start: 2010, sig: Sig::Term }, "no stale yes for the first row");
}

#[test]
fn a_held_enter_or_ctrl_enter_does_nothing() {
    let mut l = kill_list();
    assert_eq!(l.key_repeat(Key::Enter, true), Outcome::Nothing);
    assert_eq!(l.key_repeat(Key::CtrlEnter, true), Outcome::Nothing);
    assert!(!l.proc_question());
}

#[test]
fn a_click_selects_a_process_without_signalling_it() {
    let mut l = kill_list();
    assert_eq!(l.click(2, false), Outcome::Redraw);
    assert_eq!(selected_pid(&l), Some(202));
    assert_eq!(l.click(1, true), Outcome::Redraw);
    assert_eq!(selected_pid(&l), Some(201));
    assert!(!l.proc_question());
}

#[test]
fn the_selection_follows_the_pid_when_the_list_is_sorted_again() {
    let mut l = kill_list();
    l.key(Key::Down);
    assert_eq!(selected_pid(&l), Some(201));
    // The CPU sample re-sorts: `sleep` now busiest, `editor` last.
    let mut sampled = vec![proc_row(202, "sleep", 100), proc_row(200, "firefox", 900), proc_row(201, "editor", 500)];
    sampled[0].cpu_pct = Some(50.0);
    l.set_procs(sampled);
    assert_eq!(selected_pid(&l), Some(201), "the highlighted process stays highlighted, wherever it went");
}

#[test]
fn the_selection_follows_the_pid_even_before_the_user_moved() {
    // On top at open, then the re-sort lands 300 ms later: a hasty Enter must still hit what was shown.
    let mut l = kill_list();
    assert_eq!(selected_pid(&l), Some(200));
    l.set_procs(vec![proc_row(202, "sleep", 100), proc_row(201, "editor", 500), proc_row(200, "firefox", 900)]);
    assert_eq!(selected_pid(&l), Some(200));
}

#[test]
fn a_question_survives_the_sort_for_its_process() {
    let mut l = kill_list();
    let t = Instant::now();
    l.set_now(t);
    l.key(Key::CtrlEnter);
    l.set_procs(vec![proc_row(201, "editor", 500), proc_row(200, "firefox", 900)]);
    l.set_now(t + Duration::from_millis(500));
    assert_eq!(l.key(Key::Enter), Outcome::Signal { pid: 200, start: 2000, sig: Sig::Kill });
}

#[test]
fn a_question_runs_out_after_three_seconds() {
    let mut l = kill_list();
    let t = Instant::now();
    assert_eq!(l.processes_deadline(), None);
    l.set_now(t);
    l.key(Key::CtrlEnter);
    assert_eq!(l.processes_deadline(), Some(t + Duration::from_secs(3)));
    assert!(!l.processes_expire(t + Duration::from_secs(2)));
    assert!(l.processes_expire(t + Duration::from_secs(3)));
    assert_eq!(l.processes_deadline(), None);
}

#[test]
fn a_signal_that_went_keeps_the_row_marked_and_says_so_in_the_box() {
    let mut l = kill_list();
    l.signal_result(200, Sig::Term, Ok(()));
    assert_eq!(l.procs.len(), 3, "the row stays: nothing slides under the highlight");
    assert_eq!(l.message.as_deref(), Some("asked firefox to quit"));
    l.signal_result(201, Sig::Kill, Ok(()));
    assert_eq!(l.message.as_deref(), Some("killed editor"));
    assert_eq!(l.procs.len(), 3);
}

#[test]
fn a_refused_signal_says_one_word_in_the_box() {
    let mut l = kill_list();
    l.signal_result(200, Sig::Term, Err(SignalError::Denied));
    assert_eq!(l.message.as_deref(), Some("firefox: not allowed"));
    assert_eq!(l.procs.len(), 3, "the process is still there");
    l.signal_result(201, Sig::Term, Err(SignalError::Gone));
    assert_eq!(l.message.as_deref(), Some("editor: already gone"));
    assert_eq!(l.procs.len(), 2, "a process that is gone leaves the list");
    l.signal_result(202, Sig::Term, Err(SignalError::Reused));
    assert_eq!(l.message.as_deref(), Some("sleep: pid reused, nothing sent"));
    assert_eq!(l.procs.len(), 1);
}

#[test]
fn a_question_never_falls_on_another_process_when_its_row_vanishes() {
    let mut l = kill_list();
    let t = Instant::now();
    l.key(Key::Down);
    assert_eq!(selected_pid(&l), Some(201));
    set_at(&mut l, t, 0);
    assert_eq!(l.key(Key::CtrlEnter), Outcome::Asked);
    // The second sample no longer has 201: the question ends with it.
    l.set_procs(vec![proc_row(200, "firefox", 900), proc_row(202, "sleep", 100)]);
    assert!(!l.proc_question(), "the question went with its process");
    set_at(&mut l, t, 600);
    let o = l.key(Key::Enter);
    assert!(!matches!(o, Outcome::Signal { .. }), "Enter must not signal the row that slid into place: {o:?}");
}

#[test]
fn with_the_selected_process_gone_nothing_is_selected_until_a_key_moves() {
    let mut l = kill_list();
    l.key(Key::Down);
    l.set_procs(vec![proc_row(200, "firefox", 900), proc_row(202, "sleep", 100)]);
    assert_eq!(selected_pid(&l), None, "no row is selected");
    assert!(!matches!(l.key(Key::Enter), Outcome::Signal { .. }));
    assert!(!matches!(l.key(Key::CtrlEnter), Outcome::Signal { .. }));
    // A move selects a row again, and Enter then means that row.
    l.key(Key::Down);
    assert!(selected_pid(&l).is_some());
    let pid = selected_pid(&l).unwrap();
    assert!(matches!(l.key(Key::Enter), Outcome::Signal { pid: p, .. } if p == pid));
}

#[test]
fn enter_on_another_process_while_a_question_pends_does_nothing() {
    let mut l = kill_list();
    let t = Instant::now();
    set_at(&mut l, t, 0);
    l.proc_ask = Some(((999, 9990), t + Duration::from_secs(3)));
    set_at(&mut l, t, 600);
    assert_eq!(l.key(Key::Enter), Outcome::Nothing);
    assert_eq!(l.proc_ask.map(|(k, _)| k), Some((999, 9990)), "left as it was");
}

#[test]
fn no_second_signal_within_0_4_s_of_a_signal() {
    let mut l = kill_list();
    let t = Instant::now();
    set_at(&mut l, t, 0);
    assert!(matches!(l.key(Key::Enter), Outcome::Signal { .. }));
    set_at(&mut l, t, 100);
    assert_eq!(l.key(Key::Enter), Outcome::Nothing, "a double tap signals once");
    assert_eq!(l.key(Key::CtrlEnter), Outcome::Nothing);
    assert!(!l.proc_question());
    set_at(&mut l, t, 500);
    assert!(matches!(l.key(Key::Enter), Outcome::Signal { .. }), "past 0.4 s it is a new press");
}

#[test]
fn ctrl_enter_reaches_a_process_that_ignored_term() {
    let mut l = kill_list();
    let t = Instant::now();
    set_at(&mut l, t, 0);
    let Outcome::Signal { pid, sig: Sig::Term, .. } = l.key(Key::Enter) else { panic!("a quit request") };
    l.signal_result(pid, Sig::Term, Ok(()));
    assert_eq!(selected_pid(&l), Some(pid), "the row is still the highlighted one");
    set_at(&mut l, t, 600);
    assert_eq!(l.key(Key::CtrlEnter), Outcome::Asked);
    set_at(&mut l, t, 1200);
    assert!(matches!(l.key(Key::Enter), Outcome::Signal { pid: p, sig: Sig::Kill, .. } if p == pid));
}

#[test]
fn a_signalled_row_is_marked_until_the_next_read() {
    let mut l = kill_list();
    l.signal_result(200, Sig::Term, Ok(()));
    assert_eq!(l.proc_mark(200), Some(Sig::Term));
    assert_eq!(l.proc_mark(201), None);
    l.signal_result(200, Sig::Kill, Ok(()));
    assert_eq!(l.proc_mark(200), Some(Sig::Kill), "the latest signal is the mark");
    l.set_procs(vec![proc_row(200, "firefox", 900)]);
    assert_eq!(l.proc_mark(200), None, "a new read drops the marks");
}

#[test]
fn a_row_that_is_gone_leaves_and_nothing_is_selected_after_it() {
    let mut l = kill_list();
    l.signal_result(200, Sig::Term, Err(SignalError::Gone));
    assert_eq!(l.procs.len(), 2);
    assert_eq!(selected_pid(&l), None, "the neighbour must not slide under the highlight");
}

#[test]
fn a_pid_reused_between_samples_counts_as_gone() {
    let mut l = kill_list();
    let t = Instant::now();
    l.key(Key::Down);
    assert_eq!(selected_pid(&l), Some(201));
    set_at(&mut l, t, 0);
    assert_eq!(l.key(Key::CtrlEnter), Outcome::Asked);
    // The second sample has pid 201 again, with another start time: another process.
    let mut reused = proc_row(201, "stranger", 500);
    reused.start = 99_999;
    l.set_procs(vec![proc_row(200, "firefox", 900), reused, proc_row(202, "sleep", 100)]);
    assert!(!l.proc_question(), "the question was about the old process");
    assert!(l.selection_lost(), "the highlighted process is gone, the stranger is not it");
    set_at(&mut l, t, 600);
    let o = l.key(Key::Enter);
    assert!(!matches!(o, Outcome::Signal { .. }), "Enter must not reach the stranger: {o:?}");
}

#[test]
fn a_question_is_about_a_pid_and_its_start_time() {
    let mut l = kill_list();
    let t = Instant::now();
    set_at(&mut l, t, 0);
    l.key(Key::CtrlEnter);
    let (key, _) = l.proc_ask.expect("asked");
    assert_eq!(key, (200, 2000));
}
