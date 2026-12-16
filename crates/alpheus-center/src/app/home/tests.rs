//! Tests of the Home tab's own behaviour: the do-not-disturb durations.

use super::*;
use crate::app::journal::wall_secs;
use crate::app::testing::ready_app;
use crate::app::worker::{Op, Request, Update};
use crate::app::{Overlay, ToggleId};
use alpheus_common::backends::DndState;
use alpheus_common::dnd_choices::CHOICES;
use alpheus_common::launcher_ipc::DndEnd;
use alpheus_common::local_time::{local_hm, next_local};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::time::Instant;

fn k(a: &mut App, code: KeyCode) {
    a.on_key(KeyEvent::new(code, KeyModifiers::NONE), Instant::now());
}

fn on_dnd(a: &mut App) {
    a.focus = a.items().iter().position(|i| *i == Item::Toggle(ToggleId::Dnd)).unwrap();
}

/// The six durations send the panel's requests: each choice, once, as the op the worker turns into
/// the exact `Request` (`backends::notifications` pins that half).
#[test]
fn the_six_durations_send_the_panels_requests() {
    let wall = wall_secs() as i64;
    for (n, choice) in CHOICES.iter().enumerate() {
        let mut a = ready_app();
        on_dnd(&mut a);
        k(&mut a, KeyCode::Enter);
        assert!(matches!(a.overlay, Overlay::DndDurations(_)), "Enter opens the list");
        for _ in 0..n {
            k(&mut a, KeyCode::Down);
        }
        k(&mut a, KeyCode::Enter);
        assert_eq!(a.overlay, Overlay::None, "{choice:?}");
        let sent = a.take_requests();
        let [Request::Do(op)] = sent.as_slice() else { panic!("{choice:?}: {sent:?}") };
        match (n, op) {
            (0, Op::SetDnd(false))
            | (5, Op::SetDnd(true))
            | (1, Op::SetDndUntil(DndEnd::For(1800)))
            | (2, Op::SetDndUntil(DndEnd::For(3600)))
            | (3, Op::SetDndUntil(DndEnd::For(7200))) => {}
            (4, Op::SetDndUntil(DndEnd::Until(t))) => {
                let t = *t as i64;
                assert!(t > wall - 5 && t <= wall + 86_400 + 3_600, "the next 08:00: {t}");
                assert_eq!(local_hm(t), Some((8, 0)));
            }
            other => panic!("{choice:?}: {other:?}"),
        }
    }
}

#[test]
fn space_toggles_and_enter_or_right_open_the_list() {
    let mut a = ready_app();
    on_dnd(&mut a);
    k(&mut a, KeyCode::Char(' '));
    assert_eq!(a.take_requests(), vec![Request::Do(Op::SetDnd(true))], "Space toggles as today");
    k(&mut a, KeyCode::Right);
    assert!(matches!(a.overlay, Overlay::DndDurations(_)), "→ opens it");
    k(&mut a, KeyCode::Esc);
    assert_eq!(a.overlay, Overlay::None);
    assert!(a.take_requests().is_empty(), "Esc sends nothing");
}

/// The cursor starts on the choice the state marks: untimed on is `Until I turn it off`, a timed
/// end at `[quick] dnd_until` is `Until 08:00`, off is `Off`.
#[test]
fn the_list_opens_on_the_marked_choice() {
    let eight = next_local(8, 0, wall_secs() as i64).unwrap();
    for (state, want) in [(DndState::default(), 0), (DndState { on: true, until: None }, 5), (DndState { on: true, until: Some(eight) }, 4)]
    {
        let mut a = ready_app();
        on_dnd(&mut a);
        a.data.dnd = Loadable::Ready(state);
        k(&mut a, KeyCode::Enter);
        assert_eq!(a.overlay, Overlay::DndDurations(want), "{state:?}");
    }
}

#[test]
fn a_timed_dnd_reads_on() {
    let mut a = ready_app();
    let at = next_local(9, 30, wall_secs() as i64).unwrap();
    a.on_update(Update::Dnd(Ok(DndState { on: true, until: Some(at) })), Instant::now());
    assert_eq!(a.toggle_loadable(ToggleId::Dnd), Loadable::Ready(true));
    assert_eq!(a.data.dnd.ready().and_then(|s| s.until), Some(at));
}
