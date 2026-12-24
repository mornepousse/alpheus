//! Tests of what each passive source's message means.

use crate::osd::display::Osd;
use crate::osd::passive::kinds::Kinds;
use crate::osd::pill::Pill;
use crate::osd::rows::rows;
use crate::osd::tests::support::bell;
use crate::osd::tests::support::bt_on;
use crate::osd::tests::support::layout_state;
use crate::osd::tests::support::millis;
use crate::osd::tests::support::profile;
use crate::osd::tests::support::row_styles;
use crate::osd::tests::support::row_texts;
use crate::osd::tests::support::track;
use alpheus_bar::layout::segments::glyphs::KEYBOARD;
use alpheus_sources::bluetooth::bt_state::BtState;
use alpheus_sources::power::profile::Profile;
use alpheus_vocab::notify::notify_view::NotifyView;
use std::time::Duration;
use std::time::Instant;

#[test]
fn bluetooth_device_changes_do_not_show() {
    let t0 = Instant::now();
    let mut k = Kinds::default();
    assert_eq!(k.bluetooth(Some(&bt_on(&[])), t0), None, "the baseline");
    let late = t0 + Duration::from_secs(5);
    assert_eq!(k.bluetooth(Some(&bt_on(&["Headset"])), late), None, "a device connecting");
    assert_eq!(k.bluetooth(Some(&bt_on(&["Headset", "Mouse"])), late + millis(10)), None);
    assert_eq!(k.bluetooth(Some(&bt_on(&[])), late + millis(20)), None, "devices leaving");
}

#[test]
fn bluetooth_a_power_flip_shows_on_and_off() {
    let t0 = Instant::now();
    let mut k = Kinds::default();
    assert_eq!(k.bluetooth(Some(&BtState::Off), t0), None);
    let late = t0 + Duration::from_secs(5);
    assert_eq!(k.bluetooth(Some(&bt_on(&["Headset"])), late), Some(Pill::Bluetooth(true)));
    assert_eq!(k.bluetooth(Some(&BtState::Off), late + millis(10)), Some(Pill::Bluetooth(false)));
    assert_eq!(k.bluetooth(Some(&BtState::Absent), late + millis(20)), None, "the adapter went: a reset");
    assert_eq!(k.bluetooth(Some(&bt_on(&[])), late + millis(30)), None, "a new baseline");
    assert_eq!(k.bluetooth(None, late + millis(40)), None, "the bus went: a reset too");
    assert_eq!(k.bluetooth(Some(&BtState::Off), late + millis(50)), None, "a new baseline");
}

#[test]
fn dnd_shows_only_while_serving() {
    let t0 = Instant::now();
    let mut k = Kinds::default();
    assert_eq!(k.dnd(bell(false, false), t0), None, "not serving: nothing to follow");
    let late = t0 + Duration::from_secs(5);
    assert_eq!(k.dnd(bell(true, false), late), None, "still not serving");
    assert_eq!(k.dnd(bell(true, true), late + millis(10)), None, "the name acquired: the baseline");
    let later = late + Duration::from_secs(5);
    assert_eq!(k.dnd(bell(false, true), later), Some(Pill::Dnd(false)));
    assert_eq!(k.dnd(NotifyView { unread: 3, ..bell(false, true) }, later + millis(10)), None, "an unread count is not a change");
    assert_eq!(k.dnd(bell(true, true), later + millis(20)), Some(Pill::Dnd(true)));
    assert_eq!(k.dnd(bell(false, false), later + millis(30)), None, "the name lost: a reset");
    assert_eq!(k.dnd(bell(true, true), later + millis(40)), None, "a new baseline");
}

#[test]
fn profile_a_change_shows_its_label() {
    let t0 = Instant::now();
    let mut k = Kinds::default();
    assert_eq!(k.profile(Some(&profile(Some(Profile::Balanced))), t0), None);
    let late = t0 + Duration::from_secs(5);
    assert_eq!(k.profile(Some(&profile(Some(Profile::PowerSaver))), late), Some(Pill::Profile(Profile::PowerSaver)));
    assert_eq!(k.profile(Some(&profile(None)), late + millis(10)), None, "no active profile: a reset");
    assert_eq!(k.profile(Some(&profile(Some(Profile::Performance))), late + millis(20)), None, "a new baseline");
    assert_eq!(k.profile(None, late + millis(30)), None);
    let b = rows(&Pill::Profile(Profile::PowerSaver), 32);
    assert!(row_texts(&b)[0].ends_with(" Power saver "), "the panel's label: {:?}", row_texts(&b));
}

#[test]
fn track_kind_maps_to_its_pill() {
    let t0 = Instant::now();
    let mut k = Kinds::default();
    assert_eq!(k.track(Some(&track(true, "A")), t0), None);
    let late = t0 + Duration::from_secs(5);
    assert_eq!(k.track(Some(&track(true, "B")), late), Some(Pill::Track("B".into())));
    assert_eq!(k.track(None, late + millis(10)), None, "the player left");
}

#[test]
fn layout_a_new_name_shows_the_full_name() {
    let t0 = Instant::now();
    let mut k = Kinds::default();
    assert_eq!(k.layout(Some(&layout_state(Some("English (US)"))), t0), None, "the baseline");
    let late = t0 + Duration::from_secs(5);
    assert_eq!(k.layout(Some(&layout_state(Some("English (US)"))), late), None, "a focus change: the same name");
    let pill = k.layout(Some(&layout_state(Some("French (AZERTY)"))), late + millis(10));
    assert_eq!(pill, Some(Pill::Layout("French (AZERTY)".into())), "the full name, never the short code");
    let b = rows(&pill.unwrap(), 32);
    assert_eq!(row_texts(&b), [format!(" {KEYBOARD} French (AZERTY){} ", " ".repeat(15))]);
    assert_eq!(row_styles(&b), [format!(".a.{}.", ".".repeat(30))]);
    assert_eq!(k.layout(Some(&layout_state(None)), late + millis(20)), None, "no name: a reset");
    assert_eq!(k.layout(Some(&layout_state(Some("German"))), late + millis(30)), None, "a new baseline");
    assert_eq!(k.layout(None, late + millis(40)), None, "the compositor went: a reset");
    assert_eq!(k.layout(Some(&layout_state(Some("English (US)"))), late + millis(50)), None);
}

#[test]
fn layout_a_hotplug_burst_shows_one_pill_with_the_last_name() {
    let t0 = Instant::now();
    let mut osd = Osd::default();
    assert_eq!(osd.kinds.layout(Some(&layout_state(Some("English (US)"))), t0), None);
    let late = t0 + Duration::from_secs(5);
    for (n, name) in ["German", "French (AZERTY)", "English (UK)"].into_iter().enumerate() {
        let now = late + millis(n as u64);
        let pill = osd.kinds.layout(Some(&layout_state(Some(name))), now).expect("each new name shows");
        osd.show(pill, now, millis(1500));
    }
    assert_eq!(osd.shown(), Some(&Pill::Layout("English (UK)".into())), "one pill, replaced: the last name");
    assert_eq!(osd.deadline(), Some(late + millis(2) + millis(1500)));
}
