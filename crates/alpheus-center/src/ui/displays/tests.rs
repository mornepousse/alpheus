//! Tests of the Displays tab's drawing (`ui/displays.rs`): its whole screen at 80 by 24 as a
//! snapshot, the columns an output row keeps, and a panel reference that is not connected. The
//! rest of the tab's drawing is tested in `ui/tests.rs`.

use super::*;
use crate::app::action::Tab;
use crate::app::testing::ready_app;
use crate::ui::testing::draw;
use std::time::Instant;

#[test]
fn the_displays_tab_at_80_by_24_matches_its_snapshot() {
    let mut a = ready_app();
    a.go_tab(Tab::Displays, Instant::now());
    insta::assert_snapshot!("displays_tab", draw(&a, 80, 24).0.join("\n"));
}

#[test]
fn an_output_row_gives_up_its_scale_then_its_connector_as_the_placement_needs_room() {
    // The placement's 10 cells must fit: the scale column starts at 64, the next layout at 51.
    assert_eq!(Cols::fit(74, 10).pos, 64, "exactly enough for the full layout");
    assert_eq!(Cols::fit(73, 10).pos, 51, "one cell short: no scale");
    assert_eq!(Cols::fit(61, 10).pos, 51, "exactly enough without the scale");
    let compact = Cols::fit(60, 10);
    assert_eq!((compact.pos, compact.conn), (41, None), "one cell short: no connector either");
}

#[test]
fn a_reference_screen_that_is_not_connected_shows_the_brand_from_its_description() {
    let a = ready_app();
    let mut panel = Panel {
        output: "eDP-1".into(),
        field: PanelField::Reference,
        mode: crate::displays::testing::mode(2560, 1600, 60),
        scale: crate::displays::Scale::ONE,
        transform: 0,
        place: PlaceChoice::Rel(crate::displays::geometry::Relation::RightOf),
        reference: Some("Charlie Modèle 3 SERIE0003".into()),
        align: crate::displays::geometry::Align::Start,
        free: None,
        query: None,
    };
    assert_eq!(field_value(&a, &panel, PanelField::Reference), "Charlie");
    panel.reference = None;
    assert_eq!(field_value(&a, &panel, PanelField::Reference), "—");
}

fn night_screen(body: Loadable<alpheus_common::wire::night::NightBody>, w: u16, h: u16) -> String {
    let mut a = ready_app();
    a.data.night_auto = body;
    a.go_tab(Tab::Displays, Instant::now());
    draw(&a, w, h).0.join("\n")
}

#[test]
fn the_night_row_held_on_until_dawn_at_80_by_24_and_87_by_26() {
    use alpheus_common::wire::night::{NightBody, NightState};
    let held = || Loadable::Ready(NightBody::On { state: NightState::OnUntil(432), in_use: false });
    insta::assert_snapshot!("night_row_80x24", night_screen(held(), 80, 24));
    insta::assert_snapshot!("night_row_87x26", night_screen(held(), 87, 26));
}

#[test]
fn the_night_row_in_use_is_dim_and_a_refusal_replaces_the_state() {
    use alpheus_common::wire::night::{NightBody, NightState};
    insta::assert_snapshot!(
        "night_row_in_use_80x24",
        night_screen(Loadable::Ready(NightBody::On { state: NightState::Auto, in_use: true }), 80, 24)
    );
    // No light on the machine: no row at all; an older daemon: its words, in the row's place.
    assert!(!night_screen(Loadable::Ready(NightBody::Off), 80, 24).contains("Night light"));
    let older = night_screen(Loadable::Failed("the alpheus daemon is older than the control center; restart it".into()), 80, 24);
    assert!(older.contains("Night light: the alpheus daemon is older"), "{older}");
}
