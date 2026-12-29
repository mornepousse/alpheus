//! The Bluetooth tab's items and what Enter sends on a paired device.

use crate::app::center::App;
use crate::app::center::testing::ready_app;
use crate::run::worker::op::Op;
use crate::run::worker::request::Request;
use crate::run::worker::update::Update;
use crate::state::intent::command::Command;
use crate::state::intent::external::External;
use crate::state::item::Item;
use crate::state::item::toggle_id::ToggleId;
use crate::state::loadable::Loadable;
use crate::state::tab::Tab;
use alpheus_common::backends::error::BackendError;
use std::time::Instant;

const MOUSE: &str = "00:11:22:33:44:55";
const HEADSET: &str = "AA:BB:CC:DD:EE:01";

fn app() -> App {
    let mut a = ready_app();
    a.go_tab(Tab::Bluetooth, Instant::now());
    a.take_requests();
    a
}

#[test]
fn connected_devices_come_first_then_by_name() {
    let a = app();
    // ready_app pairs `Example Mouse` and `CasqueBT`, and `CasqueBT` is the connected one.
    assert_eq!(
        a.items(),
        vec![
            Item::Toggle(ToggleId::Bluetooth),
            Item::BtDevice(HEADSET.into()),
            Item::BtDevice(MOUSE.into()),
            Item::Button(Command::Open(External::Bluetooth)),
        ]
    );
}

#[test]
fn no_device_is_listed_while_the_adapter_is_off_or_the_list_is_not_there() {
    let button = |a: &App| a.items() == vec![Item::Toggle(ToggleId::Bluetooth), Item::Button(Command::Open(External::Bluetooth))];
    let mut a = app();
    if let Loadable::Ready(b) = &mut a.data.bluetooth {
        b.powered = false;
    }
    assert!(button(&a), "off");
    let mut a = app();
    a.data.paired = Loadable::Failed("bluetoothctl not found".into());
    assert!(button(&a), "failed");
    a.data.paired = Loadable::Loading;
    assert!(button(&a), "loading");
}

#[test]
fn the_search_filters_the_devices() {
    let mut a = app();
    a.search.text = "mouse".into();
    assert_eq!(a.items().len(), 3);
    assert_eq!(a.items()[1], Item::BtDevice(MOUSE.into()));
}

fn enter_on(a: &mut App, mac: &str) -> Vec<Request> {
    a.focus = a.items().iter().position(|i| *i == Item::BtDevice(mac.into())).unwrap();
    a.activate(Instant::now());
    a.take_requests()
}

#[test]
fn enter_connects_or_disconnects() {
    let mut a = app();
    assert_eq!(enter_on(&mut a, MOUSE), vec![Request::Do(Op::BtConnect { mac: MOUSE.into(), on: true })], "paired, not connected");
    a.on_update(Update::Done(Op::BtConnect { mac: MOUSE.into(), on: true }, Ok(())), Instant::now());
    a.take_requests();
    assert_eq!(enter_on(&mut a, HEADSET), vec![Request::Do(Op::BtConnect { mac: HEADSET.into(), on: false })], "connected");
}

#[test]
fn an_answer_names_the_device_and_a_failure_names_the_tool() {
    let mut a = app();
    let op = Op::BtConnect { mac: MOUSE.into(), on: true };
    a.on_update(Update::Done(op.clone(), Ok(())), Instant::now());
    assert_eq!(a.status.last.as_deref(), Some("Connected: Example Mouse"));
    a.on_update(Update::Done(op, Err(BackendError::Missing { tool: "bluetoothctl".into() })), Instant::now());
    assert_eq!(a.status.error.as_deref(), Some("Bluetooth: bluetoothctl not found"));
    let off = Op::BtConnect { mac: HEADSET.into(), on: false };
    a.on_update(Update::Done(off, Ok(())), Instant::now());
    assert_eq!(a.status.last.as_deref(), Some("Disconnected: CasqueBT"));
}

#[test]
fn a_device_reads_connecting_until_the_tool_answers() {
    let mut a = app();
    assert_eq!(a.data.bt_busy, None);
    enter_on(&mut a, MOUSE);
    assert_eq!(a.data.bt_busy, Some((MOUSE.into(), true)));
    assert_eq!(crate::app::center::tabs::bluetooth::busy_word(&a, MOUSE), Some("connecting…"));
    assert_eq!(crate::app::center::tabs::bluetooth::busy_word(&a, HEADSET), None);
    // A second press on the same device while it runs sends nothing.
    assert_eq!(enter_on(&mut a, MOUSE), vec![]);
    a.on_update(Update::Done(Op::BtConnect { mac: MOUSE.into(), on: true }, Ok(())), Instant::now());
    assert_eq!(a.data.bt_busy, None);
    enter_on(&mut a, HEADSET);
    assert_eq!(crate::app::center::tabs::bluetooth::busy_word(&a, HEADSET), Some("disconnecting…"));
    a.on_update(
        Update::Done(Op::BtConnect { mac: HEADSET.into(), on: false }, Err(BackendError::Timeout { tool: "bluetoothctl".into() })),
        Instant::now(),
    );
    assert_eq!(a.data.bt_busy, None, "a failure ends it too");
}
