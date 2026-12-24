//! Tests of the geometry: placements resolved to coordinates and deduced back.

use crate::displays::geometry::align::Align;
use crate::displays::geometry::placed::{Placed, deduce};
use crate::displays::geometry::placement::Placement;
use crate::displays::geometry::relation::Relation;
use crate::displays::geometry::*;
use crate::displays::scale::Scale;
use crate::displays::testing::mode;

fn scr(id: &str, w: i32, h: i32, p: Placement) -> Screen {
    Screen { id: id.into(), label: id.into(), enabled: true, size: (w, h), placement: p }
}
fn rel(relation: Relation, reference: &str, align: Align) -> Placement {
    Placement::Relative { relation, reference: reference.into(), align }
}
fn at(screens: &[Screen]) -> Vec<Option<(i32, i32)>> {
    resolve(screens).unwrap()
}

#[test]
fn logical_size_test() {
    assert_eq!(logical_size(mode(1920, 1080, 60), Scale::ONE, 0), (1920, 1080));
    assert_eq!(logical_size(mode(2560, 1600, 60), Scale(2000), 0), (1280, 800));
    assert_eq!(logical_size(mode(2560, 1600, 60), Scale(1200), 0), (2133, 1333), "rounded");
    for t in [1, 3, 5, 7] {
        assert_eq!(logical_size(mode(1920, 1080, 60), Scale::ONE, t), (1080, 1920), "rotation {t}");
    }
    for t in [2, 4, 6] {
        assert_eq!(logical_size(mode(1920, 1080, 60), Scale::ONE, t), (1920, 1080), "rotation {t}");
    }
}

#[test]
fn every_relation_and_every_alignment() {
    // Reference 1000×600 at the origin, screen placed 400×200.
    let cases = [
        (Relation::RightOf, Align::Start, (1000, 0)),
        (Relation::RightOf, Align::Center, (1000, 200)),
        (Relation::RightOf, Align::End, (1000, 400)),
        (Relation::LeftOf, Align::Start, (-400, 0)),
        (Relation::LeftOf, Align::Center, (-400, 200)),
        (Relation::LeftOf, Align::End, (-400, 400)),
        (Relation::Below, Align::Start, (0, 600)),
        (Relation::Below, Align::Center, (300, 600)),
        (Relation::Below, Align::End, (600, 600)),
        (Relation::Above, Align::Start, (0, -200)),
        (Relation::Above, Align::Center, (300, -200)),
        (Relation::Above, Align::End, (600, -200)),
    ];
    for (r, a, (x, y)) in cases {
        let s = [scr("R", 1000, 600, Placement::Origin), scr("S", 400, 200, rel(r, "R", a))];
        // Final shift: no negative coordinate.
        let (dx, dy) = (-x.min(0), -y.min(0));
        assert_eq!(at(&s), vec![Some((dx, dy)), Some((x + dx, y + dy))], "{r:?} {a:?}");
    }
}

#[test]
fn rounded_center() {
    // (1000 − 401) / 2 = 299.5 → 300.
    let s = [scr("R", 1000, 600, Placement::Origin), scr("S", 401, 200, rel(Relation::Below, "R", Align::Center))];
    assert_eq!(at(&s)[1], Some((300, 600)));
}

#[test]
fn scale_and_rotation_change_neighbors_place() {
    let scaled = logical_size(mode(1920, 1080, 60), Scale(1250), 0); // 1536×864
    let s = [scr("A", scaled.0, scaled.1, Placement::Origin), scr("B", 1920, 1080, rel(Relation::RightOf, "A", Align::Start))];
    assert_eq!(at(&s)[1], Some((1536, 0)));
    let rotated = logical_size(mode(1920, 1080, 60), Scale::ONE, 1); // 1080×1920
    let s = [scr("A", rotated.0, rotated.1, Placement::Origin), scr("B", 1920, 1080, rel(Relation::RightOf, "A", Align::End))];
    assert_eq!(at(&s)[1], Some((1080, 840)));
}

#[test]
fn disabled_screen_ignored() {
    let mut s = vec![
        scr("A", 1920, 1080, Placement::Origin),
        scr("B", 1920, 1080, Placement::Origin), // second origin, but disabled
        scr("C", 1920, 1080, rel(Relation::RightOf, "A", Align::Start)),
    ];
    s[1].enabled = false;
    assert_eq!(at(&s), vec![Some((0, 0)), None, Some((1920, 0))]);
}

#[test]
fn absolute_and_shift_without_negative() {
    let s = [scr("A", 1920, 1080, Placement::Origin), scr("B", 2560, 1600, Placement::Absolute { x: -213, y: 1080 })];
    assert_eq!(at(&s), vec![Some((213, 0)), Some((0, 1080))]);
}

#[test]
fn refusal_with_reason() {
    let e = |s: &[Screen]| resolve(s).unwrap_err().to_string();
    let cycle =
        [scr("A", 100, 100, rel(Relation::RightOf, "B", Align::Start)), scr("B", 100, 100, rel(Relation::RightOf, "A", Align::Start))];
    assert!(e(&cycle).starts_with("circular placement around"), "{}", e(&cycle));
    let self_ref = [scr("A", 100, 100, rel(Relation::RightOf, "A", Align::Start))];
    assert_eq!(e(&self_ref), "circular placement around A");
    let missing =
        [scr("A", 100, 100, Placement::Origin), scr("B", 100, 100, rel(Relation::Below, "Charlie Modèle 3 SERIE0003", Align::Start))];
    assert_eq!(e(&missing), "B is placed relative to Charlie, which is missing");
    let mut disabled = vec![
        scr("A", 100, 100, Placement::Origin),
        scr("B", 100, 100, rel(Relation::Below, "C", Align::Start)),
        scr("C", 100, 100, Placement::Origin),
    ];
    disabled[2].enabled = false;
    assert_eq!(e(&disabled), "B is placed relative to C, which is disabled");
    let two = [scr("A", 100, 100, Placement::Origin), scr("B", 100, 100, Placement::Origin)];
    assert_eq!(e(&two), "two origins: A and B");
    let overlapping = [scr("A", 1920, 1080, Placement::Origin), scr("B", 1920, 1080, Placement::Absolute { x: 1000, y: 500 })];
    assert_eq!(e(&overlapping), "A and B overlap");
    let mut none = vec![scr("A", 100, 100, Placement::Origin)];
    none[0].enabled = false;
    assert_eq!(e(&none), "no active screen");
    // Edges that touch: not an overlap.
    let touching = [scr("A", 1920, 1080, Placement::Origin), scr("B", 1920, 1080, Placement::Absolute { x: 1920, y: 1080 })];
    assert!(resolve(&touching).is_ok());
}

fn placed(id: &str, x: i32, y: i32, w: i32, h: i32) -> Placed {
    Placed { id: id.into(), enabled: true, x, y, size: (w, h) }
}

/// Round trip: coordinates → deduced placements → coordinates.
fn round_trip(p: &[Placed]) -> Vec<Option<(i32, i32)>> {
    let placements = deduce(p, None, None);
    let screens: Vec<Screen> = p
        .iter()
        .zip(placements)
        .map(|(s, pl)| Screen { id: s.id.clone(), label: s.id.clone(), enabled: s.enabled, size: s.size, placement: pl })
        .collect();
    resolve(&screens).unwrap()
}

#[test]
fn deduction_side_by_side_and_below() {
    let p = [placed("A", 0, 0, 1920, 1080), placed("B", 1920, 0, 1920, 1080), placed("C", 0, 1080, 2560, 1600)];
    assert_eq!(
        deduce(&p, None, None),
        vec![
            Placement::Origin,
            Placement::Relative { relation: Relation::RightOf, reference: "A".into(), align: Align::Start },
            Placement::Relative { relation: Relation::Below, reference: "A".into(), align: Align::Start },
        ]
    );
    assert_eq!(round_trip(&p), vec![Some((0, 0)), Some((1920, 0)), Some((0, 1080))]);
}

#[test]
fn deduction_of_the_machines_layout() {
    // Real readout: Alpha (213, 0), Bravo (2133, 0), internal panel (0, 1080).
    // No screen at (0, 0): the origin is the topmost one, Alpha; the panel
    // touches Alpha but no alignment gives back x = 0: absolute.
    let p = [placed("Interne", 0, 1080, 2560, 1600), placed("Alpha", 213, 0, 1920, 1080), placed("Bravo", 2133, 0, 1920, 1080)];
    assert_eq!(
        deduce(&p, None, None),
        vec![
            Placement::Absolute { x: -213, y: 1080 },
            Placement::Origin,
            Placement::Relative { relation: Relation::RightOf, reference: "Alpha".into(), align: Align::Start },
        ]
    );
    assert_eq!(round_trip(&p), vec![Some((0, 1080)), Some((213, 0)), Some((2133, 0))], "identical round trip");
}

#[test]
fn deduction_isolated_screen_and_alignments() {
    let p = [
        placed("A", 0, 0, 1920, 1080),
        placed("B", 1920, 480, 800, 600),  // to the right, bottom-aligned
        placed("C", 600, 1080, 720, 400),  // below, centered
        placed("D", 5000, 3000, 800, 600), // neighbor of no one
    ];
    let d = deduce(&p, None, None);
    assert_eq!(d[1], Placement::Relative { relation: Relation::RightOf, reference: "A".into(), align: Align::End });
    assert_eq!(d[2], Placement::Relative { relation: Relation::Below, reference: "A".into(), align: Align::Center });
    assert_eq!(d[3], Placement::Absolute { x: 5000, y: 3000 });
    assert_eq!(round_trip(&p), vec![Some((0, 0)), Some((1920, 480)), Some((600, 1080)), Some((5000, 3000))]);
}

#[test]
fn deduction_in_a_chain() {
    // C is only a neighbor of B, placed after it in the order: fixed point.
    let p = [placed("C", 3840, 0, 1920, 1080), placed("A", 0, 0, 1920, 1080), placed("B", 1920, 0, 1920, 1080)];
    let d = deduce(&p, None, None);
    assert_eq!(d[0], Placement::Relative { relation: Relation::RightOf, reference: "B".into(), align: Align::Start });
    assert_eq!(round_trip(&p), vec![Some((3840, 0)), Some((0, 0)), Some((1920, 0))]);
}

#[test]
fn deduction_forced_origin_and_avoided_screen() {
    let p = [placed("A", 0, 0, 1920, 1080), placed("B", 1920, 0, 1920, 1080)];
    let d = deduce(&p, Some(1), None);
    assert_eq!(d, vec![Placement::Relative { relation: Relation::LeftOf, reference: "B".into(), align: Align::Start }, Placement::Origin,]);
    // A avoided: neither origin nor reference; A itself stays placed against B.
    let d = deduce(&p, None, Some(0));
    assert_eq!(d[1], Placement::Origin);
    assert_eq!(d[0], Placement::Relative { relation: Relation::LeftOf, reference: "B".into(), align: Align::Start });
    // B avoided: C, right next to B, does not rely on it (absolute position).
    let p3 = [placed("A", 0, 0, 1920, 1080), placed("B", 1920, 0, 1920, 1080), placed("C", 3840, 0, 1920, 1080)];
    assert_eq!(deduce(&p3, None, Some(1))[2], Placement::Absolute { x: 3840, y: 0 });
}

#[test]
fn deduction_ignores_disabled_screens() {
    let mut p = vec![placed("A", 0, 0, 1920, 1080), placed("B", 0, 0, 1920, 1080)];
    p[0].enabled = false;
    assert_eq!(deduce(&p, None, None), vec![Placement::Origin, Placement::Origin]);
    assert_eq!(deduce(&[], None, None), Vec::<Placement>::new());
}

#[test]
fn labels() {
    assert_eq!(Relation::Below.label(), "below");
    assert_eq!(Align::End.label(Relation::RightOf), "bottom");
    assert_eq!(Align::End.label(Relation::Below), "right");
    assert_eq!(Align::Start.label(Relation::LeftOf), "top");
}
