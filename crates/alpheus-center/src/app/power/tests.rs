//! Tests of the Power tab's items: the charge limit button follows the daemon's reading, and the
//! session buttons never depend on it.

use super::*;
use crate::app::testing::ready_app;
use crate::app::worker::{Domain, Op, Request, Update, fetch, perform};
use crate::backends::BackendError;
use crate::backends::battery::testing::FakeBattery;
use alpheus_common::wire::battery::BatteryInfo;
use std::sync::Arc;
use std::time::Instant;

fn info(can_one_shot: bool, one_shot: bool) -> BatteryBody {
    BatteryBody::On(BatteryInfo {
        limit: Some((75, 80)),
        one_shot,
        can_one_shot,
        health: Some(87),
        cycles: Some(277),
        on_mains: Some(true),
    })
}

fn session_buttons(a: &crate::app::App) -> Vec<Item> {
    items(&a.session, &Loadable::Ready(BatteryBody::Off))
}

#[test]
fn the_battery_section_follows_the_daemon() {
    let a = ready_app();
    let sessions = session_buttons(&a);
    assert!(sessions.len() >= 4, "the session's own buttons: {sessions:?}");
    let with = |reading: Loadable<BatteryBody>| items(&a.session, &reading);
    let first = |v: &[Item]| v.first().cloned();

    assert_eq!(with(Loadable::Ready(BatteryBody::Off)), sessions, "off: nothing added");
    assert_eq!(with(Loadable::Loading), sessions, "not read yet");
    assert_eq!(with(Loadable::Failed("the alpheus daemon is not running".into())), sessions, "no daemon: the error is drawn, no button");
    assert_eq!(with(Loadable::Ready(info(false, false))), sessions, "cannot be pressed now (off mains, no key)");

    let can = with(Loadable::Ready(info(true, false)));
    assert_eq!(first(&can), Some(Item::Button(Command::BatteryAsk(true))));
    assert_eq!(&can[1..], &sessions[..], "the session buttons follow, in order");
    let one_shot = with(Loadable::Ready(info(true, true)));
    assert_eq!(first(&one_shot), Some(Item::Button(Command::BatteryAsk(false))), "Keep the limit during the one-shot");
    assert_eq!(&one_shot[1..], &sessions[..]);
    assert_eq!(Command::BatteryAsk(true).label(), "Charge to 100 % until unplugged");
    assert_eq!(Command::BatteryAsk(false).label(), "Keep the limit");
}

#[test]
fn the_power_tab_reads_the_battery_when_shown_and_never_on_a_period() {
    use crate::app::action::Tab;
    assert_eq!(Tab::Power.domains(), &[Domain::Battery]);
    assert_eq!(Tab::Power.refresh(), None);
    let mut a = ready_app();
    a.go_tab(Tab::Power, Instant::now());
    assert_eq!(a.take_requests(), vec![Request::Refresh(vec![Domain::Battery])]);
}

#[test]
fn an_update_fills_the_section_and_a_press_asks_the_daemon() {
    let mut a = ready_app();
    a.go_tab(crate::app::action::Tab::Power, Instant::now());
    a.take_requests();
    a.on_update(Update::Battery(Ok(info(true, false))), Instant::now());
    assert_eq!(a.focused(), Some(Item::Button(Command::BatteryAsk(true))));
    a.run_command(Command::BatteryAsk(true), Instant::now());
    assert_eq!(a.take_requests(), vec![Request::Do(Op::BatteryAsk(true))]);
}

#[test]
fn a_refused_press_shows_the_daemons_words_and_reads_again() {
    let mut a = ready_app();
    let now = Instant::now();
    a.go_tab(crate::app::action::Tab::Power, now);
    a.take_requests();
    a.on_update(Update::Battery(Ok(info(true, false))), now);
    a.run_command(Command::BatteryAsk(true), now);
    a.take_requests();
    // The laptop was unplugged after the tab drew the button (Review Focus 5): the daemon refused.
    a.on_update(Update::Done(Op::BatteryAsk(true), Err(BackendError::Daemon("not on mains".into()))), now);
    assert_eq!(a.status.error.as_deref(), Some("Battery: not on mains"));
    assert_eq!(a.take_requests(), vec![Request::Refresh(vec![Domain::Battery])], "the tab reads again");
}

#[test]
fn the_worker_reads_and_asks_through_the_daemon_client() {
    let f = Arc::new(crate::exec::fake::FakeExecutor::new());
    let mut b = crate::backends::Backends::system_isolated(f, std::env::temp_dir().join("alpheus-power-no-flag"));
    let fake = Arc::new(FakeBattery::new(Ok(info(true, false))));
    b.battery = fake.clone();
    assert_eq!(fetch(&b, Domain::Battery), Update::Battery(Ok(info(true, false))));
    assert_eq!(perform(&b, &Op::BatteryAsk(true)), Ok(()));
    assert_eq!(perform(&b, &Op::BatteryAsk(false)), Ok(()));
    assert_eq!(*fake.asked.lock().unwrap(), vec![true, false]);
    *fake.body.lock().unwrap() = Err("the alpheus daemon is not running".into());
    assert_eq!(fetch(&b, Domain::Battery), Update::Battery(Err(BackendError::Daemon("the alpheus daemon is not running".into()))));
}
