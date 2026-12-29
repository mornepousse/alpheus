//! Tests of the do-not-disturb choices, their labels, marks and requests.

use crate::dnd::choices::*;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::launcher_ipc::verbs::dnd::DndVerb;
use alpheus_common::launcher_ipc::verbs::dnd_end::DndEnd;

#[test]
fn the_six_choices_and_their_labels() {
    let labels: Vec<String> = CHOICES.iter().map(|c| label(*c, (8, 0))).collect();
    assert_eq!(labels, ["Off", "30 minutes", "1 hour", "2 hours", "Until 08:00", "Until I turn it off"]);
    assert_eq!(label(DndChoice::Until, (22, 5)), "Until 22:05");
}

#[test]
fn the_mark_sits_on_the_entry_the_state_matches() {
    let until = (8, 0);
    assert_eq!(marked(Some(false), None, until), Some(0));
    assert_eq!(marked(Some(true), None, until), Some(5));
    assert_eq!(marked(Some(true), Some((8, 0)), until), Some(4));
    assert_eq!(marked(Some(true), Some((14, 30)), until), None);
    assert_eq!(marked(None, None, until), None);
}

#[test]
fn a_choice_becomes_the_request_the_command_line_sends() {
    let (now, at) = (1_800_000_000, (8, 0));
    assert_eq!(dnd_request(DndChoice::Off, at, now), Some(Request::Dnd(DndVerb::Off)));
    assert_eq!(dnd_request(DndChoice::For(1800), at, now), Some(Request::DndOn(DndEnd::For(1800))));
    assert_eq!(dnd_request(DndChoice::Untimed, at, now), Some(Request::Dnd(DndVerb::On)));
    let Some(Request::DndOn(DndEnd::Until(t))) = dnd_request(DndChoice::Until, at, now) else { panic!("until") };
    assert!(now < t as i64 && t as i64 <= now + 90_000);
}
