//! Tests of the Wi-Fi list: what Enter does for each kind of network, what the worker runs, and that
//! only showing the tab (never its period) rescans.

use super::*;
use crate::app::action::Command;
use crate::app::testing::ready_app;
use crate::app::worker::{Domain, Request, Update, fetch_all, perform};
use crate::backends::{Backends, WifiSecurity};
use crate::exec::fake::FakeExecutor;
use std::sync::Arc;
use std::time::Duration;

const UUID: &str = "11111111-2222-4333-8444-000000000002";

fn net(ssid: &[u8], security: WifiSecurity, saved: Option<&str>, active: bool) -> WifiNetwork {
    WifiNetwork { ssid: ssid.to_vec(), signal: 60, security, saved: saved.map(String::from), active }
}

fn network_tab(list: Vec<WifiNetwork>) -> App {
    let mut a = ready_app();
    a.go_tab(Tab::Network, Instant::now());
    a.take_requests();
    a.data.wifi = Loadable::Ready(list);
    a
}

fn sent(a: &mut App) -> Vec<Op> {
    a.take_requests().into_iter().filter_map(|r| if let Request::Do(op) = r { Some(op) } else { None }).collect()
}

#[test]
fn the_list_is_followed_by_more_and_filtered_by_the_search() {
    let mut a = network_tab(vec![net(b"home-5g", WifiSecurity::Psk, None, false), net(b"cafe-guest", WifiSecurity::Open, None, false)]);
    let items = a.items();
    assert_eq!(
        &items[items.len() - 4..],
        &[
            Item::Wifi(b"home-5g".to_vec()),
            Item::Wifi(b"cafe-guest".to_vec()),
            Item::WifiMore,
            Item::Button(Command::Open(crate::app::action::External::Connections))
        ]
    );
    a.search.text = "cafe".into();
    assert!(!a.items().contains(&Item::Wifi(b"home-5g".to_vec())));
    a.search.text.clear();
    // The radio off: no list, `More…` still there.
    if let Loadable::Ready(n) = &mut a.data.network {
        n.wifi_enabled = false;
    }
    assert!(!a.items().iter().any(|i| matches!(i, Item::Wifi(_))));
    assert!(a.items().contains(&Item::WifiMore));
}

#[test]
fn each_kind_runs_the_panels_command() {
    let f = Arc::new(FakeExecutor::new());
    let b = Backends::system_isolated(f.clone(), std::env::temp_dir().join("alpheus-wifi-no-runtime"));
    let mut a = network_tab(vec![
        net(b"home-5g", WifiSecurity::Psk, Some(UUID), true),
        net(b"cafe-guest", WifiSecurity::Open, None, false),
        net(b"known", WifiSecurity::Psk, Some(UUID), false),
        net(b"office", WifiSecurity::Psk, None, false),
    ]);
    let now = Instant::now();
    for (ssid, line) in [
        ("home-5g", format!("nmcli connection down uuid {UUID}")),
        ("cafe-guest", "nmcli device wifi connect cafe-guest".to_string()),
        ("known", format!("nmcli connection up uuid {UUID}")),
    ] {
        a.wifi_activate(ssid.as_bytes(), now);
        let ops = sent(&mut a);
        assert_eq!(ops.len(), 1, "{ssid}");
        f.ok(&line, "");
        assert_eq!(perform(&b, &ops[0]), Ok(()), "{ssid}");
        assert_eq!(f.calls().last(), Some(&line));
    }
    // A new password network is the window's: a foreground command, nothing through the executor.
    let before = f.calls().len();
    a.wifi_activate(b"office", now);
    assert_eq!(sent(&mut a), vec![]);
    assert_eq!(f.calls().len(), before);
    assert_eq!(
        a.take_foreground(),
        Some(Foreground {
            argv: ["nmcli", "--ask", "device", "wifi", "connect", "office"].map(String::from).to_vec(),
            intro: Some("NetworkManager asks for the password below.".into()),
            tab: Tab::Network,
        })
    );
}

#[test]
fn an_ssid_nmcli_would_misread_has_no_action() {
    let mut a = network_tab(vec![
        net(&[0x43, 0x61, 0x66, 0xE9], WifiSecurity::Open, None, false),
        net(b"-x", WifiSecurity::Open, None, false),
        net(b"help", WifiSecurity::Psk, None, false),
    ]);
    for ssid in [&[0x43u8, 0x61, 0x66, 0xE9][..], b"-x", b"help"] {
        a.wifi_activate(ssid, Instant::now());
        assert_eq!(a.take_requests(), vec![], "{ssid:?}");
        assert_eq!(a.take_foreground(), None);
    }
}

#[test]
fn the_period_never_rescans() {
    let f = Arc::new(FakeExecutor::new());
    f.ok("nmcli -t radio wifi", "enabled\n");
    f.ok("nmcli device wifi rescan", "");
    let b = Backends::system_isolated(f.clone(), std::env::temp_dir().join("alpheus-wifi-no-runtime"));
    let mut a = ready_app();
    let t0 = Instant::now();
    a.go_tab(Tab::Network, t0);
    let first = a.take_requests();
    assert!(first.contains(&Request::Do(Op::WifiRescan)), "showing the tab rescans once: {first:?}");
    assert_eq!(first.iter().filter(|r| **r == Request::Do(Op::WifiRescan)).count(), 1);
    // Two periods of the tab: the list is not read, nothing rescans.
    for k in 1..=2u64 {
        a.on_tick(t0 + Duration::from_millis(2100 * k));
        let reqs = a.take_requests();
        assert!(!reqs.contains(&Request::Do(Op::WifiRescan)), "{reqs:?}");
        for r in reqs {
            let Request::Refresh(ds) = r else { continue };
            assert!(!ds.contains(&Domain::Wifi), "the list is not read on the period: {ds:?}");
            for d in ds {
                let _ = fetch_all(&b, d, &|_| None);
            }
        }
    }
    assert!(!f.calls().iter().any(|c| c.contains("rescan")), "{:?}", f.calls());
    // Reading the list is `--rescan no`; the rescan is only the explicit request.
    let Update::Wifi(_) = crate::app::worker::fetch(&b, Domain::Wifi) else { panic!("not a Wi-Fi read") };
    assert!(f.calls().iter().any(|c| c.ends_with("device wifi list --rescan no")));
    assert!(!f.calls().iter().any(|c| c == "nmcli device wifi rescan"));
    assert_eq!(perform(&b, &Op::WifiRescan), Ok(()));
    assert_eq!(f.calls().iter().filter(|c| *c == "nmcli device wifi rescan").count(), 1);
}

#[test]
fn the_tab_shown_reads_the_list_with_its_other_domains() {
    assert!(Tab::Network.domains().contains(&Domain::Wifi));
    assert!(!Domain::Wifi.on_period());
    assert!(Domain::Network.on_period());
}
