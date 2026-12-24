//! Tests of the Home tab's own behaviour: the do-not-disturb durations.

use crate::app::center::App;
use crate::app::center::tabs::home::test_keep_awake;
use crate::app::center::tabs::journal::wall_secs;
use crate::app::center::testing::ready_app;
use crate::run::worker::domain::Domain;
use crate::run::worker::op::Op;
use crate::run::worker::request::Request;
use crate::run::worker::update::Update;
use crate::state::item::Item;
use crate::state::item::toggle_id::ToggleId;
use crate::state::loadable::Loadable;
use crate::state::overlay::Overlay;
use crate::state::tab::Tab;
use alpheus_common::backends::notifications::dnd_state::DndState;
use alpheus_common::dnd::choices::CHOICES;
use alpheus_common::launcher_ipc::verbs::dnd_end::DndEnd;
use alpheus_common::local_time::wall_clock::{local_hm, next_local};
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

// ── The keyboard backlight ───────────────────────────────────────────

use crate::app::center::STEP;
use crate::state::item::slider_id::SliderId;
use alpheus_common::radios::kbd_backlight::Kbd;

const LED: &str = "tpacpi::kbd_backlight";

fn kbd(level: u8, max: u8) -> Kbd {
    Kbd { device: LED.into(), level, max }
}

#[test]
fn the_kbd_slider_is_listed_only_with_a_led() {
    let mut a = ready_app();
    let kinds = |a: &App| a.items().iter().filter(|i| **i == Item::Slider(SliderId::Kbd)).count();
    assert_eq!(kinds(&a), 0, "not read yet");
    a.data.kbd = Loadable::Ready(None);
    assert_eq!(kinds(&a), 0, "no LED");
    a.data.kbd = Loadable::Ready(Some(kbd(1, 2)));
    let items = a.items();
    assert_eq!(items[2], Item::Slider(SliderId::Kbd), "a row after Brightness");
    assert_eq!(items[3], Item::Toggle(ToggleId::Wifi));
    assert_eq!(a.slider_loadable(SliderId::Kbd), Loadable::Ready(50));
}

/// A ThinkPad-like LED (max 2) has three steps, the LED's own levels, 0 allowed; a percent step
/// would never leave 0.
#[test]
fn the_kbd_steps_over_the_leds_own_levels() {
    let mut a = ready_app();
    a.data.kbd = Loadable::Ready(Some(kbd(0, 2)));
    a.focus = 2;
    let now = Instant::now();
    let sent = |a: &mut App| a.take_requests();
    a.adjust(1, now);
    assert_eq!(sent(&mut a), vec![Request::Do(Op::SetKbd(LED.into(), 1))]);
    a.adjust(1, now);
    assert_eq!(sent(&mut a), vec![Request::Do(Op::SetKbd(LED.into(), 2))]);
    a.adjust(1, now);
    assert!(sent(&mut a).is_empty(), "at the top: nothing sent");
    a.adjust(-1, now);
    a.adjust(-1, now);
    assert_eq!(sent(&mut a), vec![Request::Do(Op::SetKbd(LED.into(), 1)), Request::Do(Op::SetKbd(LED.into(), 0))], "0 is allowed");
    assert_eq!(STEP, 5, "the percent step the other sliders take");
}

#[test]
fn a_press_on_the_gauge_picks_the_nearest_level() {
    let mut a = ready_app();
    a.data.kbd = Loadable::Ready(Some(kbd(0, 2)));
    a.set_slider(SliderId::Kbd, 100);
    a.set_slider(SliderId::Kbd, 50);
    assert_eq!(a.take_requests(), vec![Request::Do(Op::SetKbd(LED.into(), 2)), Request::Do(Op::SetKbd(LED.into(), 1))]);
    assert_eq!(a.data.kbd, Loadable::Ready(Some(kbd(1, 2))), "shown at once");
}

#[test]
fn a_disabled_kbd_backlight_is_never_read() {
    let mut a = ready_app();
    assert!(Tab::Home.read_domains(&a.session).contains(&Domain::KbdBacklight));
    a.session.kbd_backlight = false;
    assert!(!Tab::Home.read_domains(&a.session).contains(&Domain::KbdBacklight), "`[quick] kbd_backlight = false`");
}

// ── The `[quick]` night light switch ─────────────────────────────────

fn with_night_light(a: &mut App, on: Option<bool>) {
    a.session.night_light = Some(test_keep_awake());
    a.data.night_quick = Loadable::Ready(on);
}

#[test]
fn the_night_light_switch_sits_beside_keep_awake_with_its_rules() {
    let mut a = ready_app();
    let night = |a: &App| a.items().iter().position(|i| *i == Item::Toggle(ToggleId::NightLight));
    assert_eq!(night(&a), None, "no `toggle`: no switch");
    with_night_light(&mut a, Some(false));
    let keep = a.items().iter().position(|i| *i == Item::Toggle(ToggleId::KeepAwake)).unwrap();
    assert_eq!(night(&a), Some(keep + 1), "right after Keep awake");
    assert_eq!(a.items().last(), Some(&Item::Profile));
    // Pressed: shown at once, one op, as Keep awake's.
    a.focus = keep + 1;
    k(&mut a, KeyCode::Char(' '));
    assert_eq!(a.take_requests(), vec![Request::Do(Op::ToggleNightLight { now_on: true })]);
    assert_eq!(a.toggle_loadable(ToggleId::NightLight), Loadable::Ready(true));
    // A state that cannot be told reads as unknown, never off; pressing still runs the toggle.
    with_night_light(&mut a, None);
    assert!(a.toggle_unknown(ToggleId::NightLight) && !a.toggle_unknown(ToggleId::Dnd));
    k(&mut a, KeyCode::Char(' '));
    assert_eq!(a.take_requests(), vec![Request::Do(Op::ToggleNightLight { now_on: true })]);
}

#[test]
fn an_unconfigured_night_light_is_never_read() {
    let mut a = ready_app();
    assert!(!Tab::Home.read_domains(&a.session).contains(&Domain::NightQuick));
    with_night_light(&mut a, Some(false));
    assert!(Tab::Home.read_domains(&a.session).contains(&Domain::NightQuick));
}
