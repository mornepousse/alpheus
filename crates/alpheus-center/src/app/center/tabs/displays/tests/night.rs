//! The night light row: which items the body gives, what the arrows send, what a refusal does.

use crate::app::center::App;
use crate::app::center::testing::ready_app;
use crate::run::worker::op::Op;
use crate::run::worker::request::Request;
use crate::run::worker::update::Update;
use crate::state::item::Item;
use crate::state::loadable::Loadable;
use alpheus_common::backends::error::BackendError;
use alpheus_common::launcher_ipc::verbs::night_set::NightSet;
use alpheus_common::wire::night::NightBody;
use alpheus_common::wire::night::state::NightState;
use std::time::Instant;

fn with(body: Loadable<NightBody>) -> App {
    let mut a = ready_app();
    a.data.night_auto = body;
    a.go_tab(crate::state::tab::Tab::Displays, Instant::now());
    a.take_requests();
    a
}

fn on(state: NightState, in_use: bool) -> Loadable<NightBody> {
    Loadable::Ready(NightBody::On { state, in_use })
}

fn last(a: &App) -> Option<Item> {
    a.items().last().cloned()
}

#[test]
fn the_night_row_follows_the_body() {
    let rows = [
        (Loadable::Loading, false),
        (Loadable::Failed("the alpheus daemon is not running".into()), false),
        (Loadable::Ready(NightBody::Off), false),
        (on(NightState::Auto, false), true),
        (on(NightState::OnUntil(432), false), true),
        (on(NightState::OffUntil(450), false), true),
        (on(NightState::Auto, true), true),
    ];
    for (body, shown) in rows {
        let a = with(body.clone());
        assert_eq!(last(&a) == Some(Item::NightLight), shown, "{body:?}");
    }
    // After the outputs and the profile bar, so no earlier item moves.
    let a = with(on(NightState::Auto, false));
    assert_eq!(a.items()[0], Item::DisplayProfiles);
    assert!(matches!(a.items()[1], Item::Output(_)));
}

fn press(a: &mut App, dir: i32) -> Vec<Request> {
    a.focus = a.items().len() - 1;
    assert_eq!(a.focused(), Some(Item::NightLight));
    a.adjust(dir, Instant::now());
    a.take_requests()
}

#[test]
fn left_right_send_the_next_state() {
    let ask = |to| vec![Request::Do(Op::NightSet(to))];
    let mut a = with(on(NightState::Auto, false));
    assert_eq!(press(&mut a, 1), ask(NightSet::On));
    assert_eq!(press(&mut a, -1), ask(NightSet::Off), "auto goes back to off");
    let mut a = with(on(NightState::OnUntil(432), false));
    assert_eq!(press(&mut a, 1), ask(NightSet::Off));
    assert_eq!(press(&mut a, -1), ask(NightSet::Auto));
    let mut a = with(on(NightState::OffUntil(450), false));
    assert_eq!(press(&mut a, 1), ask(NightSet::Auto));
    assert_eq!(press(&mut a, -1), ask(NightSet::On));
    // Enter goes forward.
    let mut a = with(on(NightState::Auto, false));
    a.focus = a.items().len() - 1;
    a.activate(Instant::now());
    assert_eq!(a.take_requests(), ask(NightSet::On));
}

#[test]
fn a_light_in_use_is_not_changed() {
    let mut a = with(on(NightState::Auto, true));
    assert_eq!(press(&mut a, 1), Vec::<Request>::new());
}

#[test]
fn a_refusal_is_said_in_the_row_and_nowhere_else() {
    let mut a = with(on(NightState::Auto, false));
    press(&mut a, 1);
    a.on_update(Update::Done(Op::NightSet(NightSet::On), Err(BackendError::Daemon("night light in use".into()))), Instant::now());
    assert_eq!(a.displays.night_note.as_deref(), Some("night light in use"));
    assert_eq!(a.status.error, None, "no status line");
    assert!(a.toasts.is_empty(), "no toast");
    assert!(
        a.take_requests()
            .contains(&Request::Refresh(vec![crate::run::worker::domain::Domain::Displays, crate::run::worker::domain::Domain::NightAuto])),
        "the tab reads again"
    );
    // The next choice clears it, and a success keeps it clear.
    press(&mut a, 1);
    assert_eq!(a.displays.night_note, None);
    a.on_update(Update::Done(Op::NightSet(NightSet::On), Ok(())), Instant::now());
    assert_eq!(a.displays.night_note, None);
}
