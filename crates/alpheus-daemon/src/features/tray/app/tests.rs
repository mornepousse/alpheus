//! Tests of `TrayApp`: what it owns at rest, and that its timer exists only while a call is pending.
use super::*;
use smithay_client_toolkit::reexports::calloop::EventLoop;
use std::time::Duration;

fn noop(_: &mut (), _: Instant) {}

#[test]
fn a_new_tray_has_no_connection_no_timer_and_no_ask() {
    let t = TrayApp::new();
    assert!(t.conn().is_none());
    assert!(!t.timer.is_armed(), "nothing armed at rest");
    assert!(!t.frame_asked());
}

#[test]
fn the_timer_is_armed_only_while_a_call_is_pending() {
    let l: EventLoop<'static, ()> = EventLoop::try_new().unwrap();
    let mut t = TrayApp::new();
    t.sync_deadline(Some(&l.handle()), None, noop);
    assert!(!t.timer.is_armed(), "no call pending: no timer");
    t.sync_deadline(Some(&l.handle()), Some(Instant::now() + Duration::from_secs(2)), noop);
    assert!(t.timer.is_armed(), "a call is pending");
    t.fired();
    assert!(!t.timer.is_armed(), "fired: gone until the next sync");
    t.sync_deadline(Some(&l.handle()), Some(Instant::now() + Duration::from_secs(2)), noop);
    t.sync_deadline(Some(&l.handle()), None, noop);
    assert!(!t.timer.is_armed(), "the answer came: removed");
}

#[test]
fn an_idle_callback_is_queued_once_until_it_runs() {
    let mut t = TrayApp::new();
    assert!(!t.claim_deferred(false), "nothing kept: nothing to queue");
    assert!(t.claim_deferred(true));
    assert!(!t.claim_deferred(true), "already queued");
    t.deferred_done();
    assert!(t.claim_deferred(true), "it ran: the next answers queue another");
    assert!(t.claim_ready(true), "the ready one is its own flag");
    assert!(!t.claim_ready(true));
    t.ready_done();
    assert!(t.claim_ready(true));
}
