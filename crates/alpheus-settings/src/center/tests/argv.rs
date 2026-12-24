//! Tests of the terminal's command line.

use crate::center::{argv::managed_argv, tests::support::ask};
use alpheus_common::launcher_ipc::verbs::center::CenterAsk;
use alpheus_common::launcher_ipc::verbs::center::then::CenterThen;

#[test]
fn managed_argv_carries_the_ask() {
    let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(managed_argv(&ask(None), "42-1"), v(&["alpheus", "--managed", "42-1"]));
    assert_eq!(managed_argv(&ask(Some("network")), "42-1"), v(&["alpheus", "--managed", "42-1", "--tab", "network"]));
    let preset = CenterAsk { tab: Some("diagnostics".into()), then: Some(CenterThen::Preset("usb".into())) };
    assert_eq!(managed_argv(&preset, "42-1"), v(&["alpheus", "--managed", "42-1", "--tab", "diagnostics", "--preset", "usb"]));
    let tool = CenterAsk { tab: Some("network".into()), then: Some(CenterThen::Tool("nmtui".into())) };
    assert_eq!(managed_argv(&tool, "42-1"), v(&["alpheus", "--managed", "42-1", "--tab", "network", "--tool", "nmtui"]));
}
