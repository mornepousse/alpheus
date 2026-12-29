//! Tests of the Network tab's Shield section: which items each answer of the daemon gives, and what
//! the keys on them ask of the worker.

use crate::app::center::tabs::network::shield::{items, shield_loadable, visible};
use crate::app::center::testing::ready_app;
use crate::run::worker::op::Op;
use crate::run::worker::request::Request;
use crate::state::item::Item;
use crate::state::item::toggle_id::ToggleId;
use crate::state::loadable::Loadable;
use crate::state::tab::Tab;
use alpheus_common::wire::shield::blocked_device::BlockedDevice;
use alpheus_common::wire::shield::{NOT_CONFIGURED, ShieldBody};
use std::time::Instant;

fn dev(id: u32) -> BlockedDevice {
    BlockedDevice { id, vid_pid: "1234:5678".into(), name: format!("Stick {id}") }
}

#[test]
fn shield_items_follow_the_body() {
    let sw = Item::Toggle(ToggleId::Shield);
    let table: [(Loadable<ShieldBody>, Vec<Item>, bool); 9] = [
        (Loadable::Loading, vec![], true),
        (Loadable::Failed(NOT_CONFIGURED.into()), vec![], false),
        (Loadable::Failed("the alpheus daemon is not running".into()), vec![], true),
        (Loadable::Ready(ShieldBody::Unknown), vec![sw.clone()], true),
        (Loadable::Ready(ShieldBody::Off), vec![sw.clone()], true),
        (Loadable::Ready(ShieldBody::Unlisted), vec![sw.clone()], true),
        (Loadable::Ready(ShieldBody::Listed(vec![])), vec![sw.clone()], true),
        (Loadable::Ready(ShieldBody::Listed(vec![dev(3), dev(5)])), vec![sw.clone(), Item::ShieldDevice(3), Item::ShieldDevice(5)], true),
        (Loadable::Ready(ShieldBody::Listed(vec![dev(7)])), vec![sw, Item::ShieldDevice(7)], true),
    ];
    for (body, want, shown) in table {
        assert_eq!(items(&body), want, "{body:?}");
        assert_eq!(visible(&body), shown, "{body:?}");
    }
}

#[test]
fn the_switch_reads_the_body_and_never_reads_unknown_as_off() {
    assert_eq!(shield_loadable(&Loadable::Ready(ShieldBody::Off)), Loadable::Ready(false));
    assert_eq!(shield_loadable(&Loadable::Ready(ShieldBody::Unlisted)), Loadable::Ready(true));
    assert_eq!(shield_loadable(&Loadable::Ready(ShieldBody::Listed(vec![dev(1)]))), Loadable::Ready(true));
    assert!(shield_loadable(&Loadable::Ready(ShieldBody::Unknown)).is_failed());
    assert_eq!(shield_loadable(&Loadable::Loading), Loadable::Loading);
}

/// The Network tab with `body` answered, the focus on the item at `at`; the requests so far taken.
fn on_network(body: ShieldBody, at: &Item) -> crate::app::center::App {
    let mut a = ready_app();
    a.data.shield = Loadable::Ready(body);
    a.go_tab(Tab::Network, Instant::now());
    let i = a.items().iter().position(|i| i == at).expect("the item is on the tab");
    a.focus = i;
    a.take_requests();
    a
}

#[test]
fn enter_on_a_device_allows_its_id() {
    let mut a = on_network(ShieldBody::Listed(vec![dev(3), dev(5)]), &Item::ShieldDevice(5));
    a.activate(Instant::now());
    assert_eq!(a.take_requests(), vec![Request::Do(Op::ShieldAllow(5))]);
}

#[test]
fn enter_and_space_on_the_switch_ask_the_daemon_to_toggle() {
    let sw = Item::Toggle(ToggleId::Shield);
    let mut a = on_network(ShieldBody::Off, &sw);
    a.activate(Instant::now());
    assert_eq!(a.take_requests(), vec![Request::Do(Op::ShieldToggle)]);
}

#[test]
fn a_switch_that_cannot_be_told_asks_nothing() {
    let sw = Item::Toggle(ToggleId::Shield);
    let mut a = on_network(ShieldBody::Unknown, &sw);
    a.activate(Instant::now());
    assert_eq!(a.take_requests(), vec![], "never toggled blind");
}

#[test]
fn a_hidden_section_adds_nothing_to_the_tab() {
    let mut a = ready_app();
    a.go_tab(Tab::Network, Instant::now());
    assert_eq!(a.items().len(), 3, "the Wi-Fi switch and the two buttons");
}

#[test]
fn a_read_of_shield_fills_the_data_and_a_pending_action_holds_it_back() {
    use crate::run::worker::update::Update;
    let mut a = ready_app();
    a.on_update(Update::Shield(Ok(ShieldBody::Off)), Instant::now());
    assert_eq!(a.data.shield, Loadable::Ready(ShieldBody::Off));
    a.on_update(Update::Shield(Err(alpheus_common::backends::error::BackendError::Daemon(NOT_CONFIGURED.into()))), Instant::now());
    assert_eq!(a.data.shield, Loadable::Failed(NOT_CONFIGURED.into()));
    // An action in flight: a read that arrives meanwhile is stale and dropped.
    a.go_tab(Tab::Network, Instant::now());
    a.data.shield = Loadable::Ready(ShieldBody::Off);
    a.send_op(Op::ShieldToggle);
    a.on_update(Update::Shield(Ok(ShieldBody::Listed(vec![]))), Instant::now());
    assert_eq!(a.data.shield, Loadable::Ready(ShieldBody::Off));
}

/// No `usbguard` run every 2 s: Shield is read on entering the tab, after an action and on F5, never
/// on the periodic tick (a failed read is not retried on it either).
#[test]
fn a_tick_never_reads_shield_but_entry_and_f5_do() {
    use crate::run::worker::domain::Domain;
    use std::time::Duration;
    let shield_in = |r: Vec<Request>| r.iter().any(|q| matches!(q, Request::Refresh(ds) if ds.contains(&Domain::Shield)));
    for failed in [false, true] {
        let mut a = ready_app();
        a.data.shield =
            if failed { Loadable::Failed("the alpheus daemon is not running".into()) } else { Loadable::Ready(ShieldBody::Off) };
        let t0 = Instant::now();
        a.go_tab(Tab::Network, t0);
        assert!(shield_in(a.take_requests()), "entry reads it");
        for secs in [6, 12, 20, 40] {
            a.on_tick(t0 + Duration::from_secs(secs));
            let r = a.take_requests();
            assert!(!shield_in(r.clone()), "failed={failed}: a tick at {secs} s");
            if secs == 6 {
                assert!(
                    r.iter().any(|q| matches!(q, Request::Refresh(ds) if ds.contains(&Domain::Network))),
                    "the tab itself still refreshes"
                );
            }
        }
        a.refresh_tab(t0 + Duration::from_secs(41));
        assert!(shield_in(a.take_requests()), "F5 reads it");
    }
}
