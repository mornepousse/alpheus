//! Tests of the portal's machine: one bubble per episode, the click, the login command and the bubble's words.

use crate::portal::{
    episode::Portal,
    login::{FALLBACK_URL, bubble},
    order::Order,
};
use alpheus_common::exec::argv::Argv;
use alpheus_config::{bar::bar_config::BarConfig, modules::network_config::NetworkConfig};
use alpheus_sources::network::{link::Link, net_state::NetState, reach::Reach};
use alpheus_vocab::notify::urgency::Urgency;

const URL: &str = "http://check.example/test";

/// A primary link in connectivity state `c`: 2 carries the check URI, as the reader gives it.
fn online(link: Link, c: u8) -> NetState {
    let reach = match c {
        2 => Reach::Portal { uri: Some(URL.into()) },
        3 => Reach::Limited,
        _ => Reach::Full,
    };
    NetState::Online { link, vpns: 0, reach, connectivity: c }
}

fn machine() -> Portal {
    Portal::new(&NetworkConfig::default())
}

fn feed(p: &mut Portal, states: &[NetState]) -> Vec<Order> {
    states.iter().flat_map(|s| p.net(Some(s), true)).collect()
}

fn bubbles(orders: &[Order]) -> usize {
    orders.iter().filter(|o| matches!(o, Order::Bubble { .. })).count()
}

#[test]
fn one_bubble_per_episode() {
    let mut p = machine();
    let orders = feed(&mut p, &[online(Link::Wifi, 2), online(Link::Wifi, 2), online(Link::Wifi, 3), online(Link::Wifi, 2)]);
    assert_eq!(orders, [Order::Bubble { wifi: true }]);
    p.bubble_given(7);
    assert_eq!(p.net(Some(&online(Link::Wifi, 4)), true), [Order::Close(7)]);
    assert_eq!(p.net(Some(&online(Link::Wifi, 2)), true), [Order::Bubble { wifi: true }], "a new episode");
}

#[test]
fn zero_and_one_do_not_reset() {
    let mut p = machine();
    let orders = feed(&mut p, &[online(Link::Wifi, 2), online(Link::Wifi, 0), online(Link::Wifi, 1), online(Link::Wifi, 2)]);
    assert_eq!(bubbles(&orders), 1);
}

#[test]
fn offline_and_absent_reset() {
    for gone in [NetState::Offline, NetState::Absent] {
        let mut p = machine();
        let orders = feed(&mut p, &[online(Link::Wifi, 2), gone.clone(), online(Link::Wifi, 2)]);
        assert_eq!(bubbles(&orders), 2, "{gone:?}");
        let mut p = machine();
        feed(&mut p, &[online(Link::Wifi, 2)]);
        p.bubble_given(7);
        assert_eq!(p.net(Some(&gone), true), [Order::Close(7)], "the bubble that was shown is closed: {gone:?}");
        assert!(p.net(Some(&gone), true).is_empty(), "closed once");
    }
    let mut p = machine();
    let mut orders = feed(&mut p, &[online(Link::Wifi, 2)]);
    orders.extend(p.net(None, true));
    orders.extend(feed(&mut p, &[online(Link::Wifi, 2)]));
    assert_eq!(bubbles(&orders), 1, "the feed going down says nothing");
}

#[test]
fn no_bubble_on_three_zero_one() {
    let mut p = machine();
    let orders = feed(&mut p, &[online(Link::Wifi, 3), online(Link::Wifi, 0), online(Link::Wifi, 1), online(Link::Wifi, 4)]);
    assert!(orders.is_empty(), "{orders:?}");
}

#[test]
fn a_start_in_a_portal_is_an_edge() {
    assert_eq!(machine().net(Some(&online(Link::Wifi, 2)), true), [Order::Bubble { wifi: true }]);
}

#[test]
fn an_owed_bubble_comes_with_the_server() {
    let mut p = machine();
    assert!(p.net(Some(&online(Link::Wifi, 2)), false).is_empty());
    assert_eq!(p.serving(), [Order::Bubble { wifi: true }]);
    assert!(p.serving().is_empty(), "given once");

    let mut p = machine();
    p.net(Some(&online(Link::Wifi, 2)), false);
    p.net(Some(&online(Link::Wifi, 4)), false);
    assert!(p.serving().is_empty(), "the episode ended before the server came");
    let mut p = machine();
    p.net(Some(&online(Link::Wifi, 2)), false);
    p.net(Some(&NetState::Offline), false);
    assert!(p.serving().is_empty(), "offline forgets the debt");
}

#[test]
fn the_title_follows_the_link() {
    let (wifi, other) = (bubble(true), bubble(false));
    assert_eq!(wifi.summary, "Wi-Fi login needed");
    assert_eq!(other.summary, "Network login needed");
    assert_eq!(wifi.body, "Click to open the login page");
    assert_eq!(wifi.expire_ms, 0);
    assert_eq!(wifi.tag.as_deref(), Some("portal"));
    assert_eq!(wifi.urgency, Urgency::Normal);
    assert_eq!(wifi.actions.len(), 1);
    assert_eq!((wifi.actions[0].key.as_str(), wifi.actions[0].label.as_str()), ("default", "Open"));
    let mut p = machine();
    assert_eq!(p.net(Some(&online(Link::Ethernet, 2)), true), [Order::Bubble { wifi: false }]);
}

fn given(p: &mut Portal, id: u32) {
    assert_eq!(bubbles(&p.net(Some(&online(Link::Wifi, 2)), true)), 1);
    p.bubble_given(id);
}

#[test]
fn a_click_opens_the_url() {
    let mut p = machine();
    given(&mut p, 5);
    assert_eq!(p.clicked(5), Some(Argv::fixed(&["xdg-open", URL])));
    assert_eq!(p.clicked(5), None, "the id is forgotten");

    let cfg = BarConfig::from_text("[network]\nportal = [\"firefox\", \"--new-window\"]\n").unwrap().network;
    let mut p = Portal::new(&cfg);
    given(&mut p, 5);
    assert_eq!(p.clicked(5), Some(Argv::fixed(&["firefox", "--new-window", URL])));

    let mut p = machine();
    let no_uri = NetState::Online { link: Link::Wifi, vpns: 0, reach: Reach::Portal { uri: None }, connectivity: 2 };
    p.net(Some(&no_uri), true);
    p.bubble_given(5);
    assert_eq!(p.clicked(5), Some(Argv::fixed(&["xdg-open", FALLBACK_URL])));
}

#[test]
fn a_click_after_the_episode_spawns_nothing() {
    let mut p = machine();
    given(&mut p, 5);
    p.net(Some(&online(Link::Wifi, 4)), true);
    assert_eq!(p.clicked(5), None);
    let mut p = machine();
    given(&mut p, 5);
    assert_eq!(p.clicked(6), None, "an id that is not the episode's");
}

#[test]
fn a_link_change_inside_an_episode_gives_no_second_bubble() {
    let mut p = machine();
    let orders = feed(&mut p, &[online(Link::Wifi, 2), online(Link::Ethernet, 2)]);
    assert_eq!(orders, [Order::Bubble { wifi: true }]);
}

#[test]
fn a_bubble_a_rule_dropped_keeps_no_id() {
    let mut p = machine();
    given(&mut p, 0);
    assert_eq!(p.clicked(0), None);
    assert!(p.net(Some(&online(Link::Wifi, 4)), true).is_empty(), "nothing to close");
}

#[test]
fn empty_portal_gives_nothing() {
    let cfg = BarConfig::from_text("[network]\nportal = []\n").unwrap().network;
    let mut p = Portal::new(&cfg);
    let orders = feed(&mut p, &[online(Link::Wifi, 2), online(Link::Wifi, 4), NetState::Offline]);
    assert!(orders.is_empty());
    assert!(p.serving().is_empty());
    p.net(Some(&online(Link::Wifi, 2)), true);
    assert_eq!(p.login(), None);
}

#[test]
fn login_only_in_portal_state() {
    let mut p = machine();
    assert_eq!(p.login(), None);
    p.net(Some(&online(Link::Wifi, 2)), true);
    assert_eq!(p.login(), Some(Argv::fixed(&["xdg-open", URL])));
    for c in [3, 1, 0, 4] {
        p.net(Some(&online(Link::Wifi, 2)), true);
        p.net(Some(&online(Link::Wifi, c)), true);
        assert_eq!(p.login(), None, "state {c}");
    }
    p.net(Some(&online(Link::Wifi, 2)), true);
    p.net(Some(&NetState::Offline), true);
    assert_eq!(p.login(), None);
}

#[test]
fn the_network_table_is_read_and_checked() {
    let c = BarConfig::from_text("").unwrap();
    assert_eq!(c.network.portal, Some(Argv::fixed(&["xdg-open"])));
    assert!(BarConfig::from_text("[network]\nportal = []\n").unwrap().network.portal.is_none());
    assert_eq!(BarConfig::from_text("[network]\nportal = [\" \"]\n").unwrap_err(), "a command's program is blank, line 2");
    assert!(BarConfig::from_text("[network]\nportal = []\nx = 1\n").is_err());
    let nul = BarConfig::from_text("[network]\nportal = [\"firefox\", \"a\\u0000b\"]\n").unwrap_err();
    assert_eq!(nul, "an argument of a command holds a NUL, line 2");
}

#[test]
fn serving_outside_a_portal_keeps_the_debt() {
    let mut p = machine();
    p.net(Some(&online(Link::Wifi, 2)), false);
    p.net(Some(&online(Link::Wifi, 3)), false);
    assert!(p.serving().is_empty(), "limited, not a portal: nothing now");
    p.net(Some(&online(Link::Wifi, 2)), false);
    assert_eq!(p.serving(), [Order::Bubble { wifi: true }], "the debt was kept for the same episode");
}
