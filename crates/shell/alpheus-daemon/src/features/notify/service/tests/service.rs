//! Tests of the notification service: one sync per pass, the name not held, a click routed to its
//! owner, a late click. A server on a fake outbox; no bus, no clock, no daemon.

use crate::features::notify::service::*;
use alpheus_config::notify::notifications_config::NotificationsConfig;
use alpheus_notify::notify::center::Center;
use alpheus_session_bus::codec::reply::Reply;
use alpheus_session_bus::wire::messages::testing::FakeOutbox;
use alpheus_vocab::notify::urgency::Urgency;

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
        value: None,
    }
}

fn server(held: bool) -> Notifications {
    let mut out = FakeOutbox::default();
    let mut n = Notifications::start(&mut out, Center::new(&NotificationsConfig::default(), false));
    if held {
        n.answer(out.calls[0].0, Ok(Reply::RequestName(1)));
    }
    n
}

/// What a pass holds: the service, the server, and a counter on the sync.
struct Pass {
    service: NotifyService,
    server: Notifications,
    syncs: usize,
}

/// A post, an act and a bus output (the fan-out's `Bubbles` and `Panel` steps only mark) in one
/// pass are one sync, and the next pass, with nothing marked, is none.
#[test]
fn one_sync_per_pass() {
    let mut pass = Pass { service: NotifyService::new(), server: server(true), syncs: 0 };
    let run = |pass: &mut Pass| {
        refresh(
            pass,
            |p| &mut p.service,
            |p| {
                // The bus output routed by the pass: it marks, it never syncs.
                p.service.mark_bubbles();
                p.service.mark_panel();
            },
            |p, changed| {
                assert!(changed.bubbles() && changed.panel());
                p.syncs += 1;
            },
        );
    };
    pass.service.post_on(&mut pass.server, note("a"), Posting::PLAIN);
    pass.service.act_on(&mut pass.server, |n| n.center_mut().mark_read());
    run(&mut pass);
    assert_eq!(pass.syncs, 1, "a post, an act and a bus output in one pass are one sync");
    assert_eq!(pass.service.take_changed(), Changed::default(), "the pass took the change");
}

/// The change is taken after the routing: a panic while routing leaves it for the next pass.
#[test]
fn a_panic_in_the_routing_keeps_the_change() {
    let mut pass = Pass { service: NotifyService::new(), server: server(true), syncs: 0 };
    pass.service.post_on(&mut pass.server, note("a"), Posting::PLAIN);
    let lost = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        refresh(&mut pass, |p| &mut p.service, |_| panic!("routing"), |p, _| p.syncs += 1);
    }));
    assert!(lost.is_err());
    assert!(pass.service.take_changed().any(), "the change survived the panic");
}

#[test]
fn a_notice_is_not_posted_while_the_name_is_not_held() {
    let mut s = server(false);
    let mut service = NotifyService::new();
    assert_eq!(service.post_on(&mut s, note("a"), Posting::owned(NoticeOwner::Timer)), 0);
    assert!(!service.take_changed().any(), "nothing changed, nothing to sync");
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
