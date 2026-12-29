//! Tests of the Displays tab's drawing (`views/displays/mod.rs`): its whole screen at 80 by 24 as a
//! snapshot, the columns an output row keeps, and a panel reference that is not connected. The
//! rest of the tab's drawing is tested in `ui/tests/render.rs`.

use crate::app::center::tabs::displays::{Panel, PanelField, PlaceChoice};
use crate::app::center::testing::ready_app;
use crate::state::loadable::Loadable;
use crate::state::tab::Tab;
use crate::ui::testing::draw;
use crate::views::displays::dialogs::field_value;
use alpheus_ipc::wire::night::NightBody;
use std::time::Instant;

#[test]
fn the_displays_tab_at_80_by_24_matches_its_snapshot() {
    let mut a = ready_app();
    a.go_tab(Tab::Displays, Instant::now());
    insta::assert_snapshot!("displays_tab", draw(&a, 80, 24).0.join("\n"));
}

#[test]
fn a_reference_screen_that_is_not_connected_shows_the_brand_from_its_description() {
    let a = ready_app();
    let mut panel = Panel {
        output: "eDP-1".into(),
        field: PanelField::Reference,
        mode: alpheus_ipc::displays::testing::mode(2560, 1600, 60),
        scale: alpheus_ipc::displays::scale::Scale::ONE,
        transform: 0,
        place: PlaceChoice::Rel(alpheus_ipc::displays::geometry::relation::Relation::RightOf),
        reference: Some("Charlie Modèle 3 SERIE0003".into()),
        align: alpheus_ipc::displays::geometry::align::Align::Start,
        free: None,
        query: None,
    };
    assert_eq!(field_value(&a, &panel, PanelField::Reference), "Charlie");
    panel.reference = None;
    assert_eq!(field_value(&a, &panel, PanelField::Reference), "—");
}

fn night_screen(body: Loadable<NightBody>, w: u16, h: u16) -> String {
    let mut a = ready_app();
    a.data.night_auto = body;
    a.go_tab(Tab::Displays, Instant::now());
    draw(&a, w, h).0.join("\n")
}

#[test]
fn the_night_row_held_on_until_dawn_at_80_by_24_and_87_by_26() {
    use alpheus_ipc::wire::night::state::NightState;
    let held = || Loadable::Ready(NightBody::On { state: NightState::OnUntil(432), in_use: false });
    insta::assert_snapshot!("night_row_80x24", night_screen(held(), 80, 24));
    insta::assert_snapshot!("night_row_87x26", night_screen(held(), 87, 26));
}

#[test]
fn the_night_row_in_use_is_dim_and_a_refusal_replaces_the_state() {
    use alpheus_ipc::wire::night::state::NightState;
    insta::assert_snapshot!(
        "night_row_in_use_80x24",
        night_screen(Loadable::Ready(NightBody::On { state: NightState::Auto, in_use: true }), 80, 24)
    );
    // No light on the machine: no row at all; an older daemon: its words, in the row's place.
    assert!(!night_screen(Loadable::Ready(NightBody::Off), 80, 24).contains("Night light"));
    let older = night_screen(Loadable::Failed("the alpheus daemon is older than the control center; restart it".into()), 80, 24);
    assert!(older.contains("Night light: the alpheus daemon is older"), "{older}");
}
