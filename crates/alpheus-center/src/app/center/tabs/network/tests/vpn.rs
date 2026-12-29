//! Tests of the VPN section: which items it lists, what Enter sends and what the worker runs.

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
use crate::state::loadable::Loadable;
use crate::state::tab::Tab;
use alpheus_common::backends::network::vpn_profile::VpnProfile;
use std::sync::Arc;
use std::time::Instant;

const U1: &str = "11111111-2222-4333-8444-555555555555";
const U2: &str = "11111111-2222-4333-8444-666666666666";

fn profiles() -> Vec<VpnProfile> {
    vec![
        VpnProfile { name: "work-vpn".into(), uuid: U1.into(), active: true },
        VpnProfile { name: "home-wg".into(), uuid: U2.into(), active: false },
    ]
}

fn network_tab() -> App {
    let mut a = ready_app();
    a.go_tab(Tab::Network, Instant::now());
    a.take_requests();
    a.data.vpn = Loadable::Ready(profiles());
    a
}

#[test]
fn the_section_lists_a_profile_each_and_hides_without() {
    let a = network_tab();
    let items = a.items();
    assert_eq!(items.iter().filter(|i| matches!(i, Item::Vpn(_))).count(), 2);
    assert_eq!(
        items[items.len() - 1],
        Item::Button(crate::state::intent::command::Command::Open(crate::state::intent::external::External::Connections))
    );
    let mut none = network_tab();
    none.data.vpn = Loadable::Ready(Vec::new());
    assert!(!none.items().iter().any(|i| matches!(i, Item::Vpn(_))));
}

#[test]
fn enter_brings_a_profile_down_or_up_and_says_so() {
    let mut a = network_tab();
    a.vpn_activate(U1);
    assert_eq!(a.take_requests(), vec![Request::Do(Op::Vpn { uuid: U1.into(), up: false })]);
    assert!(!a.data.vpn.ready().unwrap()[0].active, "shown at once");
    a.vpn_activate(U2);
    assert_eq!(a.take_requests(), vec![Request::Do(Op::Vpn { uuid: U2.into(), up: true })]);
    assert_eq!(a.vpn_message(U2, true).as_deref(), Some("VPN home-wg: on"));
    a.vpn_activate("11111111-2222-4333-8444-999999999999");
    assert_eq!(a.take_requests(), vec![], "a profile that left the list is not asked");
}

#[test]
fn the_worker_reads_the_profiles_and_runs_the_panels_line() {
    let f = Arc::new(FakeExecutor::new());
    f.ok("nmcli -t -f NAME,UUID,TYPE,ACTIVE connection show", &format!("work-vpn:{U1}:vpn:yes\n"));
    f.ok(&format!("nmcli connection down uuid {U1}"), "");
    f.ok(&format!("nmcli connection up uuid {U1}"), "");
    let b = Backends::system_isolated(f.clone(), std::env::temp_dir().join("alpheus-vpn-no-runtime"));
    let Update::Vpn(Ok(v)) = fetch(&b, Domain::Vpn) else { panic!("not a VPN read") };
    assert_eq!(v, vec![VpnProfile { name: "work-vpn".into(), uuid: U1.into(), active: true }]);
    assert_eq!(perform(&b, &Op::Vpn { uuid: U1.into(), up: false }), Ok(()));
    assert_eq!(perform(&b, &Op::Vpn { uuid: U1.into(), up: true }), Ok(()));
    assert_eq!(f.calls()[1..], [format!("nmcli connection down uuid {U1}"), format!("nmcli connection up uuid {U1}")]);
}
