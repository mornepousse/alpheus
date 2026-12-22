//! Tests of the notification service: one sync per pass, the name not held, a click routed to its
//! owner, a late click. A server on a fake outbox; no bus, no clock, no daemon.

use super::*;
use crate::config::NotificationsConfig;
use crate::features::notify::Urgency;
use crate::session_bus::bus::testing::FakeOutbox;
use crate::session_bus::codec::Reply;

fn note(summary: &str) -> Incoming {
    Incoming {
        app_name: "Fictional".into(),
        replaces_id: 0,
        summary: summary.into(),
        body: String::new(),
        actions: Vec::new(),
        urgency: Urgency::Normal,
        expire_ms: -1,
        desktop_entry: None,
        category: None,
        transient: false,
        resident: false,
        tag: None,
    }
}

fn server(held: bool) -> Notifications {
    let mut out = FakeOutbox::default();
    let mut n = Notifications::start(&mut out, &NotificationsConfig::default(), false);
    if held {
        n.answer(out.calls[0].0, Ok(Reply::RequestName(1)));
    }
    n
}

#[test]
fn one_sync_per_pass() {
    let mut s = server(true);
    let mut service = NotifyService::new();
    assert!(!service.take_changed(), "nothing posted, nothing to sync");
    service.post_on(&mut s, note("a"), Posting::PLAIN);
    service.post_on(&mut s, note("b"), Posting::PLAIN);
    service.act_on(&mut s, |n| n.center_mut().mark_read());
    let syncs = (0..3).filter(|_| service.take_changed()).count();
    assert_eq!(syncs, 1, "three changes in one pass are one sync");
}

#[test]
fn a_notice_is_not_posted_while_the_name_is_not_held() {
    let mut s = server(false);
    let mut service = NotifyService::new();
    assert_eq!(service.post_on(&mut s, note("a"), Posting::owned(NoticeOwner::Timer)), 0);
    assert!(!service.take_changed(), "nothing changed, nothing to sync");
    assert!(service.clicked(1, true).is_none(), "and no owner is kept");
}

#[test]
fn a_click_is_routed_to_the_owner_of_the_notice() {
    let mut s = server(true);
    let mut service = NotifyService::new();
    let warning = service.post_on(&mut s, note("warning"), Posting::exempt(Some(NoticeOwner::Timer)));
    let login = service.post_on(&mut s, note("login"), Posting::owned(NoticeOwner::Portal));
    let other = service.post_on(&mut s, note("other"), Posting::PLAIN);
    assert_eq!(service.clicked(warning, true), Some(NoticeClick::new(NoticeOwner::Timer, warning, true)));
    assert_eq!(service.clicked(login, false), Some(NoticeClick::new(NoticeOwner::Portal, login, false)));
    assert_eq!(service.clicked(other, true), None, "a notice with no owner has no one to tell");
}

#[test]
fn a_late_click_does_nothing() {
    let mut s = server(true);
    let mut service = NotifyService::new();
    let first = service.post_on(&mut s, note("first"), Posting::owned(NoticeOwner::Portal));
    let second = service.post_on(&mut s, note("second"), Posting::owned(NoticeOwner::Portal));
    assert_ne!(first, second);
    assert_eq!(service.clicked(first, true), None, "the owner's newer notice replaced it");
    assert!(service.clicked(second, true).is_some());
}
