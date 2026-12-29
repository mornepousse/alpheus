//! Tests of the pick's gestures (`picker.rs`): Esc picks nothing, a click or Enter picks where the pointer is.

use crate::pick::pick_input::PickInput;
use crate::pick::pick_state::PickState;
use crate::pick::picker::Picker;
use crate::request::goal::Goal;
use crate::request::job::Job;
use crate::request::scope::Scope;
use crate::steps::finish::Finish;
use crate::steps::flow::Flow;
use crate::steps::notice::notice;
use crate::steps::pick_answer::PickAnswer;
use crate::steps::step::Step;

/// Escape (or a right click) ends the picker with nothing picked; the flow then copies nothing and
/// says nothing, and a later gesture changes nothing.
#[test]
fn esc_picks_nothing_and_copies_nothing() {
    let mut picker = Picker::default();
    assert_eq!(picker.apply(PickInput::Motion(10.0, 10.0)), PickState::Picking);
    assert_eq!(picker.apply(PickInput::Cancel), PickState::Cancelled);
    assert_eq!(picker.apply(PickInput::Pick), PickState::Cancelled, "the end is latched");
    let mut flow = Flow::default();
    flow.begin(Job { scope: Scope::Pick, goal: Goal::Copy });
    let g = flow.generation();
    flow.settled(g);
    assert_eq!(flow.grabbed(g, true), Step::Pick);
    let step = flow.picked(g, PickAnswer::Cancelled);
    assert_eq!(step, Step::Finish(Finish::Cancelled), "no copy step");
    assert_eq!(notice(&Finish::Cancelled, Job { scope: Scope::Pick, goal: Goal::Copy }), None, "no notice");
    assert!(!Finish::Cancelled.touches_the_clipboard());
    assert!(!flow.is_busy());
}

#[test]
fn a_click_or_enter_picks_where_the_pointer_is() {
    let mut picker = Picker::default();
    assert_eq!(picker.apply(PickInput::Pick), PickState::Picking, "nowhere to pick before the pointer came");
    picker.apply(PickInput::Motion(3.0, 4.0));
    picker.apply(PickInput::Motion(5.5, 6.5));
    assert_eq!(picker.pointer(), Some((5.5, 6.5)));
    assert_eq!(picker.apply(PickInput::Pick), PickState::Picked((5.5, 6.5)));
    assert_eq!(picker.apply(PickInput::Motion(1.0, 1.0)), PickState::Picked((5.5, 6.5)), "latched");
}
