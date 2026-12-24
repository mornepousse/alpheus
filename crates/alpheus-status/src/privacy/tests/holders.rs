//! Tests of an indicator's holders: sorted, once, capped, merged, and without the ignored names.

use crate::privacy::holders::Holders as _;
use crate::privacy::ignoring::Ignoring as _;
use crate::privacy::tests::support::app_node;
use crate::privacy::tests::support::capture_of;
use crate::privacy::tests::support::graph_link;
use crate::privacy::tests::support::indicator;
use crate::privacy::tests::support::running_node;
use alpheus_vocab::privacy::capture::Capture;
use alpheus_vocab::privacy::indicator::MAX_NAMES;

#[test]
fn names_are_deduplicated_sorted_and_capped() {
    let mut nodes = vec![(100, running_node("Audio/Source"))];
    let mut links = vec![];
    for i in (0..10u32).rev() {
        nodes.push((i + 1, app_node("Stream/Input/Audio", &format!("app{i}"))));
        links.push(graph_link(100, i + 1, true));
    }
    nodes.push((50, app_node("Stream/Input/Audio", "app3")));
    links.push(graph_link(100, 50, true));
    let c = capture_of(nodes.clone(), links.clone());
    let expect: Vec<String> = (0..8).map(|i| format!("app{i}")).collect();
    assert_eq!(c.mic.names, expect);
    assert!(!c.mic.unnamed);
    nodes.push((60, running_node("Stream/Input/Audio")));
    links.push(graph_link(100, 60, true));
    let c = capture_of(nodes, links);
    assert_eq!(c.mic.names, expect);
    assert!(c.mic.unnamed);
}

#[test]
fn without_drops_ignored_names_case_insensitively() {
    let c = Capture { mic: indicator(&["Firefox", "obs"], false), ..Capture::default() };
    let ignore = ["FIREFOX".to_string()];
    assert_eq!(c.without(&ignore).mic, indicator(&["obs"], false));
    let c = Capture { mic: indicator(&["Firefox"], false), ..Capture::default() };
    let stripped = c.without(&ignore);
    assert!(!stripped.mic.active() && stripped.is_empty());
    let c = Capture { mic: indicator(&["Firefox"], true), ..Capture::default() };
    assert!(c.without(&ignore).mic.active());
}

#[test]
fn merging_two_indicators_keeps_unnamed_and_caps_the_names() {
    assert!(indicator(&["a"], false).merged(&indicator(&[], true)).unnamed);
    assert!(indicator(&[], true).merged(&indicator(&["a"], false)).unnamed);
    let many: Vec<String> = (0..12).map(|n| format!("app{n:02}")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    assert_eq!(indicator(&many[..6], false).merged(&indicator(&many[6..], false)).names.len(), MAX_NAMES);
}
