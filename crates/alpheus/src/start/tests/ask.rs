use super::support::{args, cli};
use crate::start::ask::ask_of;
use crate::start::cli::tab_given;
use alpheus_common::launcher_ipc::verbs::center::CenterAsk;
use alpheus_common::launcher_ipc::verbs::center::then::CenterThen;

#[test]
fn tab_page_flag_opens_the_page() {
    let ask = |a: &[&str]| ask_of(&cli(a).options, tab_given(&args(a)));
    assert_eq!(ask(&["--tab", "settings"]), CenterAsk { tab: Some("settings".into()), then: None });
    assert_eq!(
        ask(&["--tab", "settings", "--page", "notifications"]),
        CenterAsk { tab: Some("settings/notifications".into()), then: None }
    );
    assert_eq!(ask(&["--tab=prefs", "--page=bar"]), CenterAsk { tab: Some("settings/bar".into()), then: None });
    // An unknown page opens the first: the page is not sent.
    assert_eq!(ask(&["--tab", "settings", "--page", "nonsense"]), CenterAsk { tab: Some("settings".into()), then: None });
}

#[test]
fn ask_of_maps_tab_preset_and_tool() {
    let ask = |a: &[&str]| ask_of(&cli(a).options, tab_given(&args(a)));
    assert_eq!(ask(&[]), CenterAsk { tab: None, then: None });
    assert_eq!(ask(&["--tab", "sound"]), CenterAsk { tab: Some("sound".into()), then: None });
    // A tab given is sent even when it is Home: the press switches, it is not a toggle.
    assert_eq!(ask(&["--tab", "home"]), CenterAsk { tab: Some("home".into()), then: None });
    assert_eq!(ask(&["--tab=home"]), CenterAsk { tab: Some("home".into()), then: None });
    assert_eq!(
        ask(&["--tab", "network", "--tool", "network"]),
        CenterAsk { tab: Some("network".into()), then: Some(CenterThen::Tool("network".into())) }
    );
    // The wire has no `then` without a tab: a tool brings its own.
    assert_eq!(ask(&["--tool", "mixer"]), CenterAsk { tab: Some("sound".into()), then: Some(CenterThen::Tool("mixer".into())) });
    assert_eq!(
        ask(&["--tool", "connections"]),
        CenterAsk { tab: Some("network".into()), then: Some(CenterThen::Tool("connections".into())) }
    );
    assert_eq!(
        ask(&["--tab", "diag", "--preset", "usb"]),
        CenterAsk { tab: Some("diagnostics".into()), then: Some(CenterThen::Preset("usb".into())) }
    );
    // The managed token is the daemon's business, never asked for.
    assert_eq!(ask(&["--managed", "1-2"]), CenterAsk::default());
}

#[test]
fn every_ask_survives_the_wire() {
    use alpheus_common::launcher_ipc::decode::RequestDecoder;
    use alpheus_common::launcher_ipc::encode::encode_request;
    use alpheus_common::launcher_ipc::request::Request;
    for a in [&[][..], &["--tab", "home"], &["--tool", "mixer"], &["--tool", "bluetooth"], &["--tab", "diag", "--preset", "usb"]] {
        let ask = ask_of(&cli(a).options, tab_given(&args(a)));
        let bytes = encode_request(&Request::Center(ask.clone()));
        let mut d = RequestDecoder::new();
        let got = d.feed(&bytes).unwrap_or_else(|e| panic!("{a:?}: {e:?}"));
        assert_eq!(got, Some(Request::Center(ask)), "{a:?}");
    }
}
