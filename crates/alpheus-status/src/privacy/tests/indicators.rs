//! Tests of the privacy model (`mod.rs`): the graph rules, the merges, the off-delay and the popup's
//! rows; no file, no daemon.

use crate::privacy::indicators::OFF_DELAY;
use crate::privacy::indicators::Privacy;
use crate::privacy::tests::support::indicator;
use crate::privacy::tests::support::mic_held_by;
use crate::privacy::tests::support::millis;
use alpheus_compositor::models::hypr::model::CAST_HOLD;
use alpheus_vocab::privacy::capture::Capture;
use alpheus_vocab::privacy::indicator::Indicator;
use std::time::Duration;
use std::time::Instant;

#[test]
fn lighting_up_is_immediate_and_going_off_waits_the_delay() {
    let t0 = Instant::now();
    let mut p = Privacy::new(Vec::new());
    assert!(p.set_sound(Some(&mic_held_by(&["firefox"])), false, t0));
    assert!(p.shown().mic.active());
    assert_eq!(p.deadline(), None);
    let t1 = t0 + Duration::from_secs(1);
    assert!(!p.set_sound(Some(&Capture::default()), false, t1), "still shown");
    assert!(p.shown().mic.active());
    assert_eq!(p.deadline(), Some(t1 + OFF_DELAY));
    assert!(!p.due(t1 + millis(400)));
    assert!(p.shown().mic.active());
    assert!(p.due(t1 + OFF_DELAY));
    assert!(p.shown().is_empty());
    assert_eq!(p.deadline(), None);
}

#[test]
fn a_later_setter_never_pushes_the_deadline_back() {
    let t0 = Instant::now();
    let mut p = Privacy::new(Vec::new());
    p.set_sound(Some(&mic_held_by(&["firefox"])), false, t0);
    p.set_sound(Some(&Capture::default()), false, t0 + millis(100));
    p.set_sound(Some(&Capture::default()), true, t0 + millis(300)); // a mute flip settles again
    p.set_casting(true, Duration::ZERO, t0 + millis(350));
    p.set_casting(false, Duration::ZERO, t0 + millis(360));
    p.set_sound(Some(&Capture::default()), false, t0 + millis(400));
    assert_eq!(p.deadline(), Some(t0 + millis(100) + OFF_DELAY));
}

#[test]
fn coming_back_within_the_delay_never_blinks() {
    let t0 = Instant::now();
    let mut p = Privacy::new(Vec::new());
    p.set_sound(Some(&mic_held_by(&["firefox"])), false, t0);
    p.set_sound(Some(&Capture::default()), false, t0 + millis(100));
    assert!(!p.shown().is_empty());
    p.set_sound(Some(&mic_held_by(&["firefox"])), false, t0 + millis(400));
    assert!(!p.shown().is_empty());
    assert_eq!(p.deadline(), None, "the pending off is cleared");
    assert!(!p.due(t0 + Duration::from_secs(5)));
    assert!(p.shown().mic.active());
}

#[test]
fn hyprland_releases_count_after_the_hold() {
    let t0 = Instant::now();
    let mut p = Privacy::new(Vec::new());
    assert!(p.set_casting(true, CAST_HOLD, t0));
    assert!(p.shown().screen.unnamed && p.shown().screen.names.is_empty());
    assert_eq!(p.deadline(), None);
    let r = t0 + millis(500);
    assert!(!p.set_casting(false, CAST_HOLD, r));
    assert!(p.shown().screen.active());
    assert_eq!(p.deadline(), Some(r + CAST_HOLD + OFF_DELAY));
    assert!(!p.due(r + CAST_HOLD + millis(200)), "the hold ended 200 ms ago: the delay counts from the release");
    assert!(p.shown().screen.active());
    assert_eq!(p.deadline(), Some(r + CAST_HOLD + OFF_DELAY));
    assert!(!p.due((r + CAST_HOLD + OFF_DELAY).checked_sub(millis(1)).unwrap()));
    assert!(p.due(r + CAST_HOLD + OFF_DELAY));
    assert!(p.shown().is_empty());
    assert_eq!(p.deadline(), None);
}

#[test]
fn a_cast_coming_back_during_the_hold_never_blinks() {
    let t0 = Instant::now();
    let mut p = Privacy::new(Vec::new());
    p.set_casting(true, CAST_HOLD, t0);
    p.set_casting(false, CAST_HOLD, t0 + millis(100));
    p.set_casting(true, CAST_HOLD, t0 + millis(600));
    assert_eq!(p.deadline(), None);
    assert!(!p.due(t0 + Duration::from_secs(9)));
    assert!(p.shown().screen.active());
}

#[test]
fn a_zero_hold_goes_off_at_release_plus_the_delay() {
    let t0 = Instant::now();
    let mut p = Privacy::new(Vec::new());
    p.set_casting(true, Duration::ZERO, t0);
    p.set_casting(false, Duration::ZERO, t0 + millis(200));
    assert_eq!(p.deadline(), Some(t0 + millis(200) + OFF_DELAY));
    assert!(p.due(t0 + millis(200) + OFF_DELAY));
    assert!(p.shown().is_empty());
}

#[test]
fn the_screen_merges_pipewire_and_the_compositor() {
    let t0 = Instant::now();
    let mut p = Privacy::new(Vec::new());
    let named = Capture { screen: indicator(&["firefox"], false), ..Capture::default() };
    p.set_sound(Some(&named), false, t0);
    p.set_casting(true, CAST_HOLD, t0);
    assert_eq!(p.shown().screen, indicator(&["firefox"], false));
    let mut q = Privacy::new(Vec::new());
    q.set_casting(true, CAST_HOLD, t0);
    assert_eq!(q.shown().screen, indicator(&[], true));
    // PipeWire's names appear when its graph catches up with the compositor.
    q.set_sound(Some(&named), false, t0 + millis(100));
    assert_eq!(q.shown().screen, indicator(&["firefox"], false));
}

#[test]
fn ignore_applies_before_the_delay() {
    let t0 = Instant::now();
    let mut p = Privacy::new(vec!["obs".into()]);
    assert!(!p.set_sound(Some(&mic_held_by(&["obs"])), false, t0));
    assert!(p.shown().is_empty());
    assert_eq!(p.deadline(), None);
}

#[test]
fn the_microphone_dims_with_the_default_source_mute() {
    let t0 = Instant::now();
    let mut p = Privacy::new(Vec::new());
    assert!(!p.mic_muted());
    assert!(p.set_sound(Some(&mic_held_by(&["firefox"])), true, t0));
    assert!(p.mic_muted());
    assert!(p.set_sound(Some(&mic_held_by(&["firefox"])), false, t0 + millis(10)), "the mute alone changes it");
    assert!(!p.mic_muted());
    assert!(!p.set_sound(Some(&mic_held_by(&["firefox"])), false, t0 + millis(20)), "nothing changed");
}

#[test]
fn a_sound_source_that_is_down_counts_as_nothing_captured() {
    let t0 = Instant::now();
    let mut p = Privacy::new(Vec::new());
    p.set_sound(Some(&mic_held_by(&["firefox"])), false, t0);
    assert!(!p.set_sound(None, false, t0 + millis(100)));
    assert!(p.shown().mic.active());
    assert_eq!(p.deadline(), Some(t0 + millis(100) + OFF_DELAY));
    assert!(p.due(t0 + millis(100) + OFF_DELAY));
    assert!(p.shown().is_empty());
}

#[test]
fn a_device_holder_lights_the_camera_at_once() {
    let t0 = Instant::now();
    let mut p = Privacy::new(Vec::new());
    assert!(p.set_devices(indicator(&["fakecam"], false), t0));
    assert_eq!(p.shown().camera.names, ["fakecam"]);
    assert_eq!(p.deadline(), None);
}

#[test]
fn device_and_pipewire_names_merge_once() {
    let t0 = Instant::now();
    let mut p = Privacy::new(Vec::new());
    let pw = Capture { camera: indicator(&["recorder"], false), ..Capture::default() };
    p.set_sound(Some(&pw), false, t0);
    assert!(p.set_devices(indicator(&["fakecam", "recorder"], false), t0));
    assert_eq!(p.shown().camera.names, ["fakecam", "recorder"]);
}

#[test]
fn a_device_holder_goes_through_the_off_delay() {
    let t0 = Instant::now();
    let mut p = Privacy::new(Vec::new());
    p.set_devices(indicator(&["fakecam"], false), t0);
    assert!(!p.set_devices(Indicator::default(), t0));
    assert_eq!(p.deadline(), Some(t0 + OFF_DELAY));
    assert!(!p.due(t0 + millis(499)));
    assert!(p.due(t0 + OFF_DELAY));
    assert!(!p.shown().camera.active());
}

#[test]
fn ignore_drops_a_device_holder() {
    let t0 = Instant::now();
    let mut p = Privacy::new(vec!["FakeCam".into()]);
    assert!(!p.set_devices(indicator(&["fakecam"], false), t0));
    assert!(p.shown().is_empty());
}

#[test]
fn a_device_back_within_the_delay_never_blinks() {
    let t0 = Instant::now();
    let mut p = Privacy::new(Vec::new());
    p.set_devices(indicator(&["fakecam"], false), t0);
    p.set_devices(Indicator::default(), t0);
    p.set_devices(indicator(&["fakecam"], false), t0 + millis(200));
    assert_eq!(p.deadline(), None);
    assert!(p.shown().camera.active());
}

/// While PipeWire names a holder of the screen, a compositor's release adds no deadline of its own:
/// the screen stays lit by PipeWire.
#[test]
fn a_release_adds_no_deadline_while_pipewire_holds_the_screen() {
    let t0 = Instant::now();
    let mut p = Privacy::new(Vec::new());
    let named = Capture { screen: indicator(&["firefox"], false), ..Capture::default() };
    p.set_sound(Some(&named), false, t0);
    p.set_casting(true, CAST_HOLD, t0);
    p.set_casting(false, CAST_HOLD, t0 + millis(100));
    assert_eq!(p.deadline(), None);
}

/// A recording alpheus runs lights the screen at once, named `alpheus` (the compositor and PipeWire
/// may not see a recorder that bypasses them), beside what PipeWire names; it goes off one delay
/// after the recording ends, as any holder does. Nothing else is lit.
#[test]
fn recording_lights_the_privacy_screen_glyph() {
    let t0 = Instant::now();
    let mut p = Privacy::new(Vec::new());
    assert!(p.set_recording(true, t0), "lit at once");
    assert_eq!(p.shown().screen, Indicator { names: vec!["alpheus".into()], unnamed: false });
    assert!(!p.shown().mic.active() && !p.shown().camera.active());
    assert!(!p.set_recording(true, t0 + millis(10)), "no change");
    let cast = Capture { screen: indicator(&["obs"], false), ..Capture::default() };
    p.set_sound(Some(&cast), false, t0 + millis(20));
    assert_eq!(p.shown().screen.names, ["alpheus", "obs"], "both holders");
    p.set_sound(Some(&Capture::default()), false, t0 + millis(30));
    assert!(!p.set_recording(false, t0 + millis(100)), "going off waits the delay");
    assert!(p.shown().screen.active());
    assert_eq!(p.shown().screen.names, ["alpheus"], "obs went, alpheus stays shown");
    assert_eq!(p.deadline(), Some(t0 + millis(100) + OFF_DELAY));
    assert!(!p.due((t0 + millis(100) + OFF_DELAY).checked_sub(millis(1)).unwrap()));
    assert!(p.due(t0 + millis(100) + OFF_DELAY));
    assert!(p.shown().is_empty());
    // The ignore list applies to alpheus as to any name.
    let mut ignoring = Privacy::new(vec!["Alpheus".into()]);
    assert!(!ignoring.set_recording(true, t0));
    assert!(ignoring.shown().is_empty());
}
