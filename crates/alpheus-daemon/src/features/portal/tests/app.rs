use crate::features::portal::app::*;
use alpheus_bar::state::msg::Msg;
use alpheus_common::exec::argv::Argv;
use alpheus_common::exec::error::ExecError;
use alpheus_common::exec::fake::FakeExecutor;
use alpheus_common::exec::output::Output;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_config::bar::bar_config::BarConfig;
use alpheus_notify::portal::order::Order;
use alpheus_sources::network::link::Link;
use alpheus_sources::network::net_state::NetState;
use alpheus_sources::network::reach::Reach;

const URL: &str = "http://check.example/test";

fn portal_state() -> Msg {
    Msg::Network(Some(NetState::Online { link: Link::Wifi, vpns: 0, reach: Reach::Portal { uri: Some(URL.into()) }, connectivity: 2 }))
}

fn app() -> PortalApp {
    PortalApp::new(&BarConfig::default())
}

#[test]
fn a_click_spawns_the_argv_and_the_url() {
    let (mut p, exec) = (app(), FakeExecutor::new());
    exec.respond(&format!("xdg-open {URL}"), Ok(Output::ok("")));
    assert_eq!(p.feed(&portal_state(), true), [Order::Bubble { wifi: true }]);
    p.given(9);
    p.clicked(9, &exec);
    assert_eq!(exec.calls(), [format!("xdg-open {URL}")]);
    p.clicked(9, &exec);
    assert_eq!(exec.calls().len(), 1, "the click is answered once");
    p.clicked(10, &exec);
    assert_eq!(exec.calls().len(), 1, "another notification is not ours");
}

#[test]
fn an_opener_that_cannot_start_logs_one_word() {
    let (mut p, exec) = (app(), FakeExecutor::new());
    let argv = Argv::fixed(&["xdg-open", URL]);
    exec.respond(&format!("xdg-open {URL}"), Err(ExecError::NotFound));
    assert_eq!(run(&argv, &exec), "portal: open could not start (not found)");
    exec.respond(&format!("xdg-open {URL}"), Ok(Output::ok("")));
    assert_eq!(run(&argv, &exec), "portal: open");
    assert_eq!(exec.calls().len(), 2, "one spawn each, no retry");
    p.feed(&portal_state(), true);
    p.given(9);
    exec.respond(&format!("xdg-open {URL}"), Err(ExecError::NotFound));
    p.clicked(9, &exec);
    assert_eq!(exec.calls().len(), 3, "an opener that cannot start does not panic");
}

#[test]
fn the_row_opens_the_page_in_portal_state_only() {
    let (mut p, exec) = (app(), FakeExecutor::new());
    exec.respond(&format!("xdg-open {URL}"), Ok(Output::ok("")));
    p.open(&exec);
    assert!(exec.calls().is_empty(), "no portal: nothing to open");
    p.feed(&portal_state(), true);
    p.open(&exec);
    assert_eq!(exec.calls(), [format!("xdg-open {URL}")]);
}

#[test]
fn the_server_taking_its_name_gives_an_owed_bubble() {
    let mut p = app();
    assert!(p.feed(&portal_state(), false).is_empty());
    let view = alpheus_vocab::notify::notify_view::NotifyView { unread: 0, dnd: false, serving: true };
    assert_eq!(p.feed(&Msg::Notifications(view), true), [Order::Bubble { wifi: true }]);
}

#[test]
fn portal_login_opens_only_in_portal_state() {
    let (mut p, exec) = (app(), FakeExecutor::new());
    exec.respond(&format!("xdg-open {URL}"), Ok(Output::ok("")));
    assert_eq!(p.request(&exec), Reply::Error("no login page".into()));
    assert!(exec.calls().is_empty(), "no portal: nothing runs");
    p.feed(&portal_state(), true);
    assert_eq!(p.request(&exec), Reply::Done);
    assert_eq!(exec.calls(), [format!("xdg-open {URL}")]);
    // The page left (online again): refused again.
    p.feed(&Msg::Network(Some(NetState::Online { link: Link::Wifi, vpns: 0, reach: Reach::Full, connectivity: 4 })), true);
    assert_eq!(p.request(&exec), Reply::Error("no login page".into()));
    assert_eq!(exec.calls().len(), 1);
}
