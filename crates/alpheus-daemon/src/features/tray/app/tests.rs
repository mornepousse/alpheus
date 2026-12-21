//! Tests of `TrayApp`: what it owns at rest, and that its timer exists only while a call is pending.
use super::*;

#[test]
fn a_new_tray_has_no_connection_no_timer_and_no_ask() {
    let t = TrayApp::new();
    assert!(t.conn().is_none());
    assert!(!t.timer.is_armed(), "nothing armed at rest");
    assert!(!t.frame_asked());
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
