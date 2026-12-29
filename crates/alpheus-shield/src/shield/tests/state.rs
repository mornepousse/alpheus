//! Tests of Shield mode's model (`mod.rs`): the flag's readings and edges, the switch attempt, the
//! status text and the verbs; no clock, no daemon.

use crate::shield::run::job::Job;
use crate::shield::run::run_outcome::RunOutcome;
use crate::shield::run::shield_mail::ShieldMail;
use crate::shield::state::Shield;
use crate::shield::state::edge::Edge;
use crate::shield::state::finish::Finish;
use crate::shield::state::reason::Reason;
use crate::shield::usb::Parsed;
use crate::shield::usb::UsbDevice;
use alpheus_config::commands::shield_config::ShieldConfig;
use std::time::Duration;
use std::time::Instant;

/// The instant a test counts from.
fn start_time() -> Instant {
    Instant::now()
}

/// `base` plus `s` seconds.
fn seconds_after(base: Instant, s: u64) -> Instant {
    base + Duration::from_secs(s)
}

/// A worker's report of `job`, `generation` and `outcome`, with no listing.
fn done_mail(job: Job, generation: u64, outcome: RunOutcome) -> ShieldMail {
    ShieldMail::Done { job, generation, outcome, listed: None }
}

/// A model that has seen the flag off, with a switch to on begun.
fn switching_on(now: Instant) -> (Shield, u64) {
    let mut s = Shield::default();
    s.observe(Some(false));
    let (target, g) = s.begin_switch(now).expect("a switch starts");
    assert!(target, "off -> on");
    (s, g)
}

/// What a new model says when the one read it began ends as `o`.
fn list_finish(o: RunOutcome) -> Finish {
    let mut s = Shield::default();
    s.begin_list();
    s.done(done_mail(Job::List, 0, o), start_time()).unwrap()
}

#[test]
fn the_first_reading_seeds() {
    let mut s = Shield::default();
    assert_eq!(s.observe(Some(true)), None);
    assert_eq!(s.state(), Some(true));
    let mut s = Shield::default();
    assert_eq!(s.observe(None), None, "unknown is no seed");
    assert_eq!(s.observe(Some(false)), None, "the first known reading seeds");
    assert_eq!(s.observe(Some(true)), Some(Edge::On));
}

#[test]
fn a_change_is_an_edge() {
    let mut s = Shield::default();
    s.observe(Some(false));
    assert_eq!(s.observe(Some(false)), None, "same state");
    assert_eq!(s.observe(Some(true)), Some(Edge::On));
    assert_eq!(s.observe(Some(true)), None);
    assert_eq!(s.observe(Some(false)), Some(Edge::Off));
}

#[test]
fn unknown_in_between_changes_nothing() {
    let mut s = Shield::default();
    s.observe(Some(true));
    assert_eq!(s.observe(None), None);
    assert_eq!(s.state(), None);
    assert_eq!(s.observe(Some(true)), None, "on, unknown, on");
    s.observe(None);
    assert_eq!(s.observe(Some(false)), Some(Edge::Off), "on, unknown, off");
}

#[test]
fn the_unknown_spell_is_noted_once() {
    let mut s = Shield::default();
    s.observe(Some(true));
    assert!(!s.first_unknown(), "known: nothing to note");
    s.observe(None);
    assert!(s.first_unknown());
    assert!(!s.first_unknown(), "once per spell");
    s.observe(Some(true));
    s.observe(None);
    assert!(s.first_unknown(), "a new spell");
}

#[test]
fn the_view_follows_the_config() {
    let mut c = ShieldConfig::default();
    let s = Shield::default();
    let v = s.view(&c, Instant::now());
    assert_eq!((v.state, v.can_list, v.can_allow), (None, true, false), "USBGuard's list by default");
    c.blocked = None;
    c.allow = Some(alpheus_common::exec::argv::Argv::fixed(&["x", "{id}"]));
    let v = s.view(&c, Instant::now());
    assert_eq!((v.can_list, v.can_allow), (false, true));
}

#[test]
fn the_attempt_ends_on_the_flag_the_exit_or_the_deadline() {
    let now = start_time();
    // The flag first, then the exit.
    let (mut s, g) = switching_on(now);
    let (edge, fin) = s.flag(Some(true), seconds_after(now, 1));
    assert_eq!((edge, fin), (Some(Edge::On), Some(Finish::Switched(true))));
    assert_eq!(s.done(done_mail(Job::Switch(true), g, RunOutcome::Exited(Some(0))), seconds_after(now, 2)), None, "late Done: slot only");
    // The exit 0 first, then the flag within the grace.
    let (mut s, g) = switching_on(now);
    assert_eq!(s.done(done_mail(Job::Switch(true), g, RunOutcome::Exited(Some(0))), seconds_after(now, 2)), None);
    assert_eq!(s.flag(Some(true), seconds_after(now, 3)).1, Some(Finish::Switched(true)));
    // A non-zero exit fails at once.
    let (mut s, g) = switching_on(now);
    assert_eq!(
        s.done(done_mail(Job::Switch(true), g, RunOutcome::Exited(Some(3))), seconds_after(now, 2)),
        Some(Finish::SwitchFailed(true, Reason::Exit(3)))
    );
    // A signal.
    let (mut s, g) = switching_on(now);
    assert_eq!(s.done(done_mail(Job::Switch(true), g, RunOutcome::Exited(None)), now), Some(Finish::SwitchFailed(true, Reason::Killed)));
    // Exit 0, then 5 s with no flag.
    let (mut s, g) = switching_on(now);
    s.done(done_mail(Job::Switch(true), g, RunOutcome::Exited(Some(0))), seconds_after(now, 10));
    assert_eq!(s.expired(seconds_after(now, 14)), None, "inside the grace");
    assert_eq!(s.expired(seconds_after(now, 15)), Some(Finish::SwitchFailed(true, Reason::NoChangeAfter)));
    // Nothing for 60 s.
    let (mut s, _) = switching_on(now);
    assert_eq!(s.expired(seconds_after(now, 59)), None);
    assert_eq!(s.expired(seconds_after(now, 60)), Some(Finish::SwitchFailed(true, Reason::NoChangeIn60)));
    // The worker's own deadline.
    let (mut s, g) = switching_on(now);
    assert_eq!(
        s.done(done_mail(Job::Switch(true), g, RunOutcome::TimedOut), seconds_after(now, 60)),
        Some(Finish::SwitchFailed(true, Reason::NoChangeIn60))
    );
    // Output past the cap: keep waiting for the flag; the bound says output too long.
    let (mut s, g) = switching_on(now);
    assert_eq!(s.done(done_mail(Job::Switch(true), g, RunOutcome::Capped), seconds_after(now, 5)), None);
    assert_eq!(s.expired(seconds_after(now, 60)), Some(Finish::SwitchFailed(true, Reason::OutputTooLong)));
    let (mut s, g) = switching_on(now);
    s.done(done_mail(Job::Switch(true), g, RunOutcome::Capped), seconds_after(now, 5));
    assert_eq!(s.flag(Some(true), seconds_after(now, 6)).1, Some(Finish::Switched(true)), "capped, then the flag");
    // The 5 s grace after an exit 0 is not cut by the 60 s bound, and it says so.
    let (mut s, g) = switching_on(now);
    s.done(done_mail(Job::Switch(true), g, RunOutcome::Exited(Some(0))), seconds_after(now, 58));
    assert_eq!(s.deadline(), Some(seconds_after(now, 63)));
    assert_eq!(s.expired(seconds_after(now, 60)), None, "the command ended at 58 s: its flag has until 63 s");
    assert_eq!(s.flag(Some(true), seconds_after(now, 62)).1, Some(Finish::Switched(true)), "a flag at 62 s still counts");
    let (mut s, g) = switching_on(now);
    s.done(done_mail(Job::Switch(true), g, RunOutcome::Exited(Some(0))), seconds_after(now, 58));
    assert_eq!(s.expired(seconds_after(now, 63)), Some(Finish::SwitchFailed(true, Reason::NoChangeAfter)));
    // Missing and unstartable programs, and a panicked worker.
    for (o, r) in [
        (RunOutcome::NotFound, Reason::NotFound),
        (RunOutcome::CouldNotStart, Reason::CouldNotStart),
        (RunOutcome::WorkerFailed, Reason::CouldNotStart),
    ] {
        let (mut s, g) = switching_on(now);
        assert_eq!(s.done(done_mail(Job::Switch(true), g, o), now), Some(Finish::SwitchFailed(true, r)));
    }
}

#[test]
fn a_late_change_clears_failed() {
    let now = start_time();
    let (mut s, g) = switching_on(now);
    s.done(done_mail(Job::Switch(true), g, RunOutcome::Exited(Some(1))), now);
    assert!(s.view(&ShieldConfig::default(), now).failed_until.is_some());
    // The helper finished after all: the flag appears, long after `failed`.
    let (edge, fin) = s.flag(Some(true), seconds_after(now, 3));
    assert_eq!((edge, fin), (Some(Edge::On), None), "an edge as any other, no attempt to end");
    assert_eq!(s.view(&ShieldConfig::default(), seconds_after(now, 3)).failed_until, None);
}

#[test]
fn one_action_slot_until_done() {
    let now = start_time();
    let (mut s, g) = switching_on(now);
    assert!(s.action_busy());
    assert_eq!(s.begin_switch(now), None);
    assert_eq!(s.begin_allow(7, "Test Stick".into(), now), None);
    // The bound passes, the attempt fails, the slot is still held (a setuid helper the deadline cannot kill).
    assert!(s.expired(seconds_after(now, 60)).is_some());
    assert!(s.action_busy(), "held until its worker reports");
    assert_eq!(s.begin_switch(seconds_after(now, 61)), None);
    assert_eq!(s.begin_allow(7, "x".into(), seconds_after(now, 61)), None);
    assert_eq!(s.done(done_mail(Job::Switch(true), g, RunOutcome::Exited(Some(0))), seconds_after(now, 70)), None);
    assert!(!s.action_busy());
    assert!(s.begin_allow(7, "x".into(), seconds_after(now, 71)).is_some());
}

#[test]
fn a_late_done_frees_the_slot_only() {
    let now = start_time();
    let (mut s, g) = switching_on(now);
    s.expired(seconds_after(now, 60));
    let (_, g2) = {
        // The first worker reports, then a second attempt runs.
        s.done(done_mail(Job::Switch(true), g, RunOutcome::Exited(Some(0))), seconds_after(now, 61));
        s.begin_switch(seconds_after(now, 62)).unwrap()
    };
    assert_ne!(g, g2);
    // A stray report for the first generation cannot end the second attempt.
    assert_eq!(s.done(done_mail(Job::Switch(true), g, RunOutcome::Exited(Some(5))), seconds_after(now, 63)), None);
    assert!(s.switching(), "the second attempt is untouched");
}

#[test]
fn one_read_at_a_time() {
    let mut s = Shield::default();
    assert!(s.begin_list());
    assert!(!s.begin_list(), "the second asker joins the read");
    let p = Parsed { devices: vec![UsbDevice { id: 1, vid_pid: "1234:5678".into(), name: "Test Stick".into() }], more: false };
    let m = ShieldMail::Done { job: Job::List, generation: 0, outcome: RunOutcome::Exited(Some(0)), listed: Some(p.clone()) };
    assert_eq!(s.done(m, start_time()), Some(Finish::Listed(p)));
    assert!(s.begin_list(), "free again");
    let failed = |o| list_finish(o);
    assert_eq!(failed(RunOutcome::TimedOut), Finish::ListFailed(Reason::TimedOut));
    assert_eq!(failed(RunOutcome::Capped), Finish::ListFailed(Reason::OutputTooLong));
    assert_eq!(failed(RunOutcome::Exited(Some(1))), Finish::ListFailed(Reason::Exit(1)));
    assert_eq!(failed(RunOutcome::NotFound), Finish::ListFailed(Reason::NotFound));
}

#[test]
fn a_read_does_not_hold_the_action_slot() {
    let mut s = Shield::default();
    s.observe(Some(true));
    assert!(s.begin_list());
    assert!(!s.action_busy());
    assert!(s.begin_switch(start_time()).is_some());
    s.done(done_mail(Job::List, 0, RunOutcome::TimedOut), start_time());
    assert!(s.action_busy(), "a read's report never frees the action slot");
}

#[test]
fn unknown_state_starts_nothing() {
    let mut s = Shield::default();
    assert_eq!(s.begin_switch(start_time()), None);
    s.observe(Some(true));
    s.observe(None);
    assert_eq!(s.begin_switch(start_time()), None);
    assert!(!s.action_busy(), "a refused start holds nothing");
}

#[test]
fn a_failed_switch_shows_for_four_seconds_and_clears_once() {
    let now = start_time();
    let (mut s, g) = switching_on(now);
    s.done(done_mail(Job::Switch(true), g, RunOutcome::Exited(Some(1))), now);
    let c = ShieldConfig::default();
    assert_eq!(s.view(&c, now).failed_until, Some(seconds_after(now, 4)));
    assert!(!s.due(seconds_after(now, 3)));
    assert!(s.due(seconds_after(now, 4)));
    assert_eq!(s.view(&c, seconds_after(now, 4)).failed_until, None);
    assert!(!s.due(seconds_after(now, 5)), "once");
}

#[test]
fn a_failed_switch_is_not_in_the_view_from_its_end_time_even_before_due_runs() {
    let now = start_time();
    let (mut s, g) = switching_on(now);
    s.done(done_mail(Job::Switch(true), g, RunOutcome::Exited(Some(1))), now);
    let c = ShieldConfig::default();
    // `due` has not run: the view alone decides, at the last instant before the end and at it.
    assert_eq!(s.view(&c, seconds_after(now, 4).checked_sub(Duration::from_millis(1)).unwrap()).failed_until, Some(seconds_after(now, 4)));
    assert_eq!(s.view(&c, seconds_after(now, 4)).failed_until, None, "an end time that has come is not shown");
}

#[test]
fn the_deadline_follows_the_grace() {
    let now = start_time();
    let mut s = Shield::default();
    assert_eq!(s.deadline(), None);
    let (mut s2, g) = switching_on(now);
    assert_eq!(s2.deadline(), Some(seconds_after(now, 60)));
    s2.done(done_mail(Job::Switch(true), g, RunOutcome::Exited(Some(0))), seconds_after(now, 3));
    assert_eq!(s2.deadline(), Some(seconds_after(now, 8)), "the grace");
    s2.flag(Some(true), seconds_after(now, 4));
    assert_eq!(s2.deadline(), None, "none after a success");
    // An allow never arms the shield's timer.
    s.observe(Some(true));
    s.begin_allow(7, "Test Stick".into(), now);
    assert_eq!(s.deadline(), None);
    // A failure leaves none either.
    let (mut s3, g) = switching_on(now);
    s3.done(done_mail(Job::Switch(true), g, RunOutcome::Exited(Some(2))), now);
    assert_eq!(s3.deadline(), None);
}

#[test]
fn an_allow_ends_on_its_exit() {
    let now = start_time();
    let mut s = Shield::default();
    s.observe(Some(true));
    let g = s.begin_allow(7, "Test Stick".into(), now).unwrap();
    assert_eq!(s.done(done_mail(Job::Allow(7), g, RunOutcome::Exited(Some(0))), now), Some(Finish::Allowed(7, "Test Stick".into())));
    let g = s.begin_allow(8, "Other".into(), now).unwrap();
    assert_eq!(s.done(done_mail(Job::Allow(8), g, RunOutcome::Exited(Some(1))), now), Some(Finish::AllowFailed(8, Reason::Exit(1))));
    for (o, r) in
        [(RunOutcome::Capped, Reason::OutputTooLong), (RunOutcome::TimedOut, Reason::TimedOut), (RunOutcome::NotFound, Reason::NotFound)]
    {
        let g = s.begin_allow(9, "Other".into(), now).unwrap();
        assert_eq!(s.done(done_mail(Job::Allow(9), g, o), now), Some(Finish::AllowFailed(9, r)));
    }
}
