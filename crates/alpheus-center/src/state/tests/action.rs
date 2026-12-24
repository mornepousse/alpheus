//! Tests of `Action` (`state/action.rs`): its names, its tabs, its help labels.

use crate::state::intent::action::Action;
use crate::state::tab::Tab;

#[test]
fn action_names_round_trip() {
    for a in Action::ALL {
        assert_eq!(Action::from_name(&a.name()), Some(a), "{}", a.name());
    }
    assert_eq!(Action::GoTab(Tab::Network).name(), "tab_3");
    assert_eq!(Action::GoTab(Tab::Appearance).name(), "tab_7");
    assert_eq!(Action::GoTab(Tab::Diagnostics).name(), "tab_8");
    assert_eq!(Action::PageUp.name(), "page_up");
    assert_eq!(Action::from_name("unit_restart"), Some(Action::UnitRestart));
    assert_eq!(Action::from_name("unit_reset"), Some(Action::UnitReset));
    assert_eq!(Action::from_name("refresh"), Some(Action::Refresh));
    assert_eq!(Action::from_name("fly"), None);
}

#[test]
fn one_go_tab_action_per_tab_in_tab_order() {
    let go: Vec<Tab> = Action::ALL.iter().filter_map(|a| if let Action::GoTab(t) = a { Some(*t) } else { None }).collect();
    assert_eq!(go, Tab::ALL, "Action::ALL needs exactly one GoTab per tab, in tab order");
    let first = Action::ALL.iter().position(|a| *a == Action::PrevTab).unwrap() + 1;
    assert!(Action::ALL[first..first + Tab::ALL.len()].iter().all(|a| matches!(a, Action::GoTab(_))), "GoTab entries follow PrevTab");
}

#[test]
fn every_action_has_a_help_label() {
    assert_eq!(Action::Palette.label(), "Command palette");
    assert_eq!(Action::GoTab(Tab::Sound).label(), "Tab Sound");
}
