//! Tests of the airplane row: when it is listed, what Space does, and what the worker runs.

use crate::app::center::App;
use crate::app::center::testing::ready_app;
use crate::backends::set::Backends;
use crate::exec::fake::FakeExecutor;
use crate::run::worker::domain::Domain;
use crate::run::worker::fetch::fetch;
use crate::run::worker::op::Op;
use crate::run::worker::perform::perform;
use crate::run::worker::request::Request;
use crate::run::worker::update::Update;
use crate::state::item::Item;
use crate::state::item::toggle_id::ToggleId;
use crate::state::loadable::Loadable;
use crate::state::tab::Tab;
use alpheus_common::radios::rfkill::airplane::Airplane;
use std::sync::Arc;
use std::time::Instant;

fn network_tab(state: Option<Airplane>) -> App {
    let mut a = ready_app();
    a.go_tab(Tab::Network, Instant::now());
    a.take_requests();
    a.data.airplane = Loadable::Ready(state);
    a
}

#[test]
fn the_row_is_first_when_listed_and_absent_when_hidden() {
    let a = network_tab(Some(Airplane::Off));
    assert_eq!(a.items()[0], Item::Toggle(ToggleId::Airplane));
    assert_eq!(a.items()[1], Item::Toggle(ToggleId::Wifi));
    for hidden in [Loadable::Ready(None), Loadable::Loading] {
        let mut a = network_tab(None);
        a.data.airplane = hidden;
        assert_eq!(a.items()[0], Item::Toggle(ToggleId::Wifi), "no row without a switch to show");
    }
}

#[test]
fn space_flips_it_at_once_and_asks_the_worker() {
    let mut a = network_tab(Some(Airplane::Off));
    a.toggle(ToggleId::Airplane, Instant::now());
    assert_eq!(a.data.airplane, Loadable::Ready(Some(Airplane::On)));
    assert_eq!(a.take_requests(), vec![Request::Do(Op::SetAirplane(true))]);
    a.toggle(ToggleId::Airplane, Instant::now());
    assert_eq!(a.take_requests(), vec![Request::Do(Op::SetAirplane(false))]);
}

#[test]
fn a_hard_block_has_nothing_to_flip() {
    let mut a = network_tab(Some(Airplane::HardBlocked));
    a.toggle(ToggleId::Airplane, Instant::now());
    assert_eq!(a.take_requests(), vec![]);
    assert!(a.airplane_hard_blocked());
}

#[test]
fn the_worker_reads_the_switch_and_runs_the_panels_line() {
    let f = Arc::new(FakeExecutor::new());
    f.ok("rfkill block wlan bluetooth wwan", "");
    f.ok("rfkill unblock wlan bluetooth wwan", "");
    let b = Backends::system_isolated(f.clone(), std::env::temp_dir().join("alpheus-airplane-no-runtime"));
    assert_eq!(fetch(&b, Domain::Airplane), Update::Airplane(Ok(None)), "no rfkill tree: no row");
    assert_eq!(perform(&b, &Op::SetAirplane(true)), Ok(()));
    assert_eq!(perform(&b, &Op::SetAirplane(false)), Ok(()));
    assert_eq!(f.calls(), ["rfkill block wlan bluetooth wwan", "rfkill unblock wlan bluetooth wwan"]);
    assert_eq!(Op::SetAirplane(true).domains(), &[Domain::Airplane]);
}

#[test]
fn the_network_tab_reads_the_switch_with_its_connections() {
    assert!(Tab::Network.domains().contains(&Domain::Airplane));
}
