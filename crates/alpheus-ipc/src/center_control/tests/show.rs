//! Tests of the request's wire form.

use crate::center_control::show::*;
use crate::launcher_ipc::verbs::center::then::CenterThen;

pub(super) fn show(tab: &str, then: Option<CenterThen>) -> Show {
    Show { tab: tab.into(), then }
}

#[test]
fn show_round_trips() {
    for s in [
        show("sound", None),
        show("diagnostics", Some(CenterThen::Preset("slow-boot".into()))),
        show("network", Some(CenterThen::Tool("nmtui".into()))),
    ] {
        assert_eq!(decode(&encode(&s)), Some(s));
    }
    assert_eq!(encode(&show("sound", None)), "show sound\n");
    assert_eq!(encode(&show("a", Some(CenterThen::Tool("b".into())))), "show a tool=b\n");
}

#[test]
fn show_refuses_long_or_odd_lines() {
    let long = format!("show {}\n", "a".repeat(80));
    for l in [
        "",
        "show",
        "show \n",
        "toggle\n",
        "show sound extra\n",
        "show sound preset=\n",
        "show sound foo=x\n",
        "show  sound\n",
        "show sound\tx\n",
        "show So/und\n",
        "show sound preset=a b\n",
        &long,
    ] {
        assert_eq!(decode(l), None, "{l:?}");
    }
}
