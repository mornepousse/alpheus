//! Tests of the sound's trigger rules: the baseline, the grace, the level, the mute and the sink's name card.

use crate::osd::heard::Heard;
use crate::osd::pill::Pill;
use crate::osd::tests::support::OUT;
use crate::osd::tests::support::device;
use crate::osd::tests::support::millis;
use crate::osd::tests::support::settled_watch;
use crate::osd::tests::support::sound_state;
use crate::osd::tests::support::volume;
use crate::osd::watch::GRACE;
use crate::osd::watch::Watch;
use crate::osd::watch::moved;
use alpheus_common::backends::sound::volume::Volume;
use alpheus_sources::sound::sound_state::SoundState;
use std::time::Duration;
use std::time::Instant;

#[test]
fn the_first_state_is_the_baseline_and_a_restart_takes_a_new_one() {
    let (mut w, late) = settled_watch();
    assert_eq!(w.sound(Some(&sound_state(90, false, 100, false)), late, false), Heard::Show(Pill::Volume(volume(90, false))));
    assert_eq!(w.sound(None, late, false), Heard::Quiet, "pw-dump went down");
    assert_eq!(
        w.sound(Some(&sound_state(50, false, 100, false)), late + millis(10), false),
        Heard::Baseline,
        "its first dump after the restart"
    );
    assert_eq!(w.sound(Some(&sound_state(55, false, 100, false)), late + millis(500), false), Heard::Quiet, "inside the new grace");
    assert_eq!(
        w.sound(Some(&sound_state(60, false, 100, false)), late + millis(1010), false),
        Heard::Show(Pill::Volume(volume(60, false)))
    );
}

#[test]
fn nothing_shows_within_the_grace_and_a_change_at_its_end_does() {
    let t0 = Instant::now();
    let mut w = Watch::default();
    assert_eq!(w.sound(Some(&sound_state(84, false, 100, false)), t0, false), Heard::Baseline);
    assert_eq!(
        w.sound(Some(&sound_state(90, false, 100, true)), t0 + millis(999), false),
        Heard::Quiet,
        "WirePlumber restoring levels at login"
    );
    assert_eq!(
        w.sound(Some(&sound_state(91, false, 100, true)), t0 + GRACE, false),
        Heard::Show(Pill::Volume(volume(91, false))),
        "at exactly 1 s"
    );
}

#[test]
fn only_a_moved_level_or_a_flipped_mute_shows() {
    assert!(moved(volume(64, false), volume(65, false)));
    assert!(moved(volume(64, false), volume(64, true)));
    assert!(!moved(volume(64, true), volume(64, true)));
    let (mut w, late) = settled_watch();
    let relabelled = SoundState { sink_name: device(OUT, "Speakers (renamed)"), ..sound_state(84, false, 100, false) };
    assert_eq!(w.sound(Some(&relabelled), late, false), Heard::Quiet, "a label alone is no change");
    assert_eq!(
        w.sound(Some(&sound_state(84, true, 100, false)), late + millis(1), false),
        Heard::Show(Pill::Volume(volume(84, true))),
        "mute flipped"
    );
    let unknown = SoundState { sink: None, ..sound_state(84, true, 100, false) };
    assert_eq!(w.sound(Some(&unknown), late + millis(2), false), Heard::Quiet, "a volume not known yet");
    assert_eq!(
        w.sound(Some(&sound_state(50, false, 100, false)), late + millis(3), false),
        Heard::Quiet,
        "known again, at another level: the new baseline, no pill"
    );
    assert_eq!(
        w.sound(Some(&sound_state(51, false, 100, false)), late + millis(4), false),
        Heard::Show(Pill::Volume(volume(51, false))),
        "then compared with it"
    );
}

#[test]
fn a_default_sink_switch_shows_its_name_then_a_grace() {
    let (mut w, late) = settled_watch();
    let headset = |p: u8| SoundState {
        sink: Some(volume(p, false)),
        sink_name: device("bluez_output.headset", "Headset"),
        ..sound_state(0, false, 100, false)
    };
    assert_eq!(w.sound(Some(&headset(40)), late, false), Heard::Show(Pill::Sink { label: "Headset".into(), volume: volume(40, false) }));
    assert_eq!(w.sound(Some(&headset(45)), late + millis(300), false), Heard::Quiet, "its level restored inside the grace, no pill shown");
    assert_eq!(w.sound(Some(&headset(50)), late + GRACE + millis(1), false), Heard::Show(Pill::Volume(volume(50, false))));
    let speakers = sound_state(70, false, 100, false);
    let back = late + Duration::from_secs(3);
    assert_eq!(w.sound(Some(&speakers), back, false), Heard::Show(Pill::Sink { label: "Desk speakers".into(), volume: volume(70, false) }));
    let other = SoundState { sink_name: device("hdmi", "Screen"), ..sound_state(30, false, 100, false) };
    assert_eq!(
        w.sound(Some(&other), back + millis(200), false),
        Heard::Quiet,
        "a second switch inside the first one's grace, no card shown"
    );
}

/// Inside the grace a switch starts, a shown card follows the default
/// (switch to A, then B 400 ms later: the card says B) and its level (a key pressed during the
/// grace); with no pill shown, the grace still keeps quiet.
#[test]
fn a_shown_card_follows_a_switch_and_a_level_inside_the_grace() {
    let (mut w, late) = settled_watch();
    let a = SoundState { sink_name: device("bluez_output.a", "Headset A"), ..sound_state(40, false, 100, false) };
    let b = |p: u8| SoundState { sink_name: device("bluez_output.b", "Headset B"), ..sound_state(p, false, 100, false) };
    assert_eq!(w.sound(Some(&a), late, false), Heard::Show(Pill::Sink { label: "Headset A".into(), volume: volume(40, false) }));
    assert_eq!(
        w.sound(Some(&b(30)), late + millis(400), true),
        Heard::Show(Pill::Sink { label: "Headset B".into(), volume: volume(30, false) }),
        "the shown card now says B"
    );
    assert_eq!(
        w.sound(Some(&b(35)), late + millis(600), true),
        Heard::Show(Pill::Sink { label: "Headset B".into(), volume: volume(35, false) }),
        "a key inside B's grace: the card's level follows"
    );
    assert_eq!(w.sound(Some(&b(36)), late + millis(700), false), Heard::Quiet, "no pill shown: the grace keeps quiet");
    assert_eq!(w.sound(Some(&b(36)), late + millis(800), true), Heard::Quiet, "unmoved: nothing to update");
    assert_eq!(
        w.sound(Some(&b(50)), late + millis(1400), true),
        Heard::Show(Pill::Volume(volume(50, false))),
        "past B's grace (from 400 ms): the volume pill"
    );
}

/// A switch to a node whose volume is not known yet shows its card once
/// the volume arrives, inside the switch's grace; later than that, the level is a new baseline.
#[test]
fn a_switch_before_its_volume_shows_the_card_once_the_volume_is_known() {
    let (mut w, late) = settled_watch();
    let headset = |v: Option<Volume>| SoundState {
        sink: v,
        sink_name: device("bluez_output.headset", "Headset"),
        ..sound_state(0, false, 100, false)
    };
    assert_eq!(w.sound(Some(&headset(None)), late, false), Heard::Quiet, "its volume not known yet");
    assert_eq!(
        w.sound(Some(&headset(Some(volume(40, false)))), late + millis(50), false),
        Heard::Show(Pill::Sink { label: "Headset".into(), volume: volume(40, false) }),
        "known: the card"
    );
    assert_eq!(w.sound(Some(&headset(Some(volume(45, false)))), late + millis(300), false), Heard::Quiet, "once, then the grace");
    let back = late + Duration::from_secs(3);
    let speakers = |v: Option<Volume>| SoundState { sink: v, ..sound_state(0, false, 100, false) };
    assert_eq!(w.sound(Some(&speakers(None)), back, false), Heard::Quiet);
    assert_eq!(
        w.sound(Some(&speakers(Some(volume(70, false)))), back + GRACE, false),
        Heard::Quiet,
        "known only once the switch's grace is over: a new baseline, no card"
    );
    let hdmi = |v: Option<Volume>| SoundState { sink: v, sink_name: device("hdmi", "Screen"), ..sound_state(0, false, 100, false) };
    assert_eq!(w.sound(Some(&hdmi(None)), back + GRACE + millis(1), false), Heard::Quiet);
    assert_eq!(w.sound(Some(&speakers(None)), back + GRACE + millis(2), false), Heard::Quiet, "switched again before hdmi's volume came");
    assert_eq!(
        w.sound(Some(&hdmi(Some(volume(20, false)))), back + GRACE + millis(3), false),
        Heard::Quiet,
        "hdmi's card is no longer pending"
    );
}

/// The sound model and the watch together: whether pw-dump names the
/// new default before its node arrives, or its node arrives before its volume, the card shows
/// once, with the node's label and level.
#[test]
fn the_card_survives_a_default_named_before_its_node_or_its_volume() {
    const INITIAL: &str = include_str!("../../../../alpheus-sources/tests/fixtures/pw-dump-initial.json");
    let meta = r#"[{"id":40,"type":"PipeWire:Interface:Metadata","metadata":[{"subject":0,"key":"default.audio.sink","type":"Spa:String:JSON","value":{"name":"new-headset"}}]}]"#;
    let bare = r#"[{"id":200,"type":"PipeWire:Interface:Node","info":{"props":{"media.class":"Audio/Sink","node.name":"new-headset","node.description":"New headset"},"params":{}}}]"#;
    let full = r#"[{"id":200,"type":"PipeWire:Interface:Node","info":{"props":{"media.class":"Audio/Sink","node.name":"new-headset","node.description":"New headset"},"params":{"Props":[{"channelVolumes":[0.125,0.125],"mute":false}]}}}]"#;
    for (order, deltas) in [("named first", [meta, bare, full]), ("volume last", [bare, meta, full])] {
        let mut seen = Vec::new();
        let text = format!("{INITIAL}{}\n{}\n{}\n", deltas[0], deltas[1], deltas[2]);
        let _ = alpheus_sources::sound::pipewire::follow::follow(
            text.as_bytes(),
            alpheus_sources::sound::pipewire::scope::Scope::Osd,
            &mut |s| {
                seen.push(s);
                true
            },
        );
        let t0 = Instant::now();
        let mut w = Watch::default();
        let heard: Vec<Heard> = seen
            .iter()
            .enumerate()
            .map(|(i, s)| w.sound(Some(s), t0 + Duration::from_secs(i.min(1) as u64 * 5) + millis(10 * i as u64), false))
            .collect();
        assert_eq!(heard[0], Heard::Baseline, "{order}");
        let card = Heard::Show(Pill::Sink { label: "New headset".into(), volume: volume(50, false) });
        assert_eq!(heard.iter().filter(|h| **h != Heard::Quiet).count(), 2, "{order}: the baseline and one card: {heard:?}");
        assert_eq!(heard.last(), Some(&card), "{order}: {seen:?}");
    }
}

#[test]
fn a_device_appearing_or_going_shows_nothing_and_starts_a_grace() {
    let (mut w, late) = settled_watch();
    let none = SoundState { sink: None, sink_name: None, ..sound_state(0, false, 100, false) };
    assert_eq!(w.sound(Some(&none), late, false), Heard::Quiet, "the default sink went");
    assert_eq!(w.sound(Some(&sound_state(84, false, 100, false)), late + millis(100), false), Heard::Quiet, "it came back");
    assert_eq!(w.sound(Some(&sound_state(85, false, 100, false)), late + millis(900), false), Heard::Quiet, "inside its grace");
    assert_eq!(
        w.sound(Some(&sound_state(87, false, 100, false)), late + millis(1050), false),
        Heard::Quiet,
        "the grace counts from when it came back, not from when it went"
    );
    assert_eq!(
        w.sound(Some(&sound_state(86, false, 100, false)), late + millis(1100), false),
        Heard::Show(Pill::Volume(volume(86, false)))
    );
}

#[test]
fn a_default_source_appearing_or_going_shows_nothing_and_starts_its_grace() {
    let (mut w, late) = settled_watch();
    let none = SoundState { source: None, source_name: None, ..sound_state(84, false, 0, false) };
    assert_eq!(w.sound(Some(&none), late, false), Heard::Quiet, "the default source went");
    assert_eq!(w.sound(Some(&sound_state(84, false, 100, true)), late + millis(100), false), Heard::Quiet, "it came back");
    assert_eq!(w.sound(Some(&sound_state(84, false, 90, false)), late + millis(900), false), Heard::Quiet, "a flip inside its grace");
    assert_eq!(
        w.sound(Some(&sound_state(84, false, 85, true)), late + millis(1050), false),
        Heard::Quiet,
        "the grace counts from when it came back, not from when it went"
    );
    assert_eq!(w.sound(Some(&sound_state(84, false, 80, false)), late + millis(1101), false), Heard::Show(Pill::Mic(volume(80, false))));
}

/// The microphone shows only when its mute flips; a level change never does (WebRTC apps move the
/// capture gain during a call). With levels gone, the old rule keeping the microphone quiet 500 ms
/// after a sink pill has nothing left to guard: a flip shows. See docs/decisions.md, "The
/// microphone pill shows only when its mute flips".
#[test]
fn the_microphone_shows_only_when_its_mute_flips() {
    let (mut w, late) = settled_watch();
    for (i, level) in [97, 92, 88, 93, 71, 100, 64].into_iter().enumerate() {
        let t = late + millis(40 * i as u64);
        assert_eq!(w.sound(Some(&sound_state(84, false, level, false)), t, false), Heard::Quiet, "a call's gain control at {level}%");
    }
    let t = late + Duration::from_secs(1);
    assert_eq!(w.sound(Some(&sound_state(84, false, 64, true)), t, false), Heard::Show(Pill::Mic(volume(64, true))), "muted");
    assert_eq!(w.sound(Some(&sound_state(84, false, 50, true)), t + millis(100), false), Heard::Quiet, "a level while muted");
    assert_eq!(
        w.sound(Some(&sound_state(84, false, 50, false)), t + millis(200), false),
        Heard::Show(Pill::Mic(volume(50, false))),
        "live again"
    );
    let u = t + Duration::from_secs(2);
    assert_eq!(w.sound(Some(&sound_state(90, false, 50, false)), u, false), Heard::Show(Pill::Volume(volume(90, false))));
    assert_eq!(
        w.sound(Some(&sound_state(90, false, 50, true)), u + millis(100), false),
        Heard::Show(Pill::Mic(volume(50, true))),
        "100 ms after a sink pill: shown anyway"
    );
    let v = u + Duration::from_secs(2);
    assert_eq!(
        w.sound(Some(&sound_state(80, false, 50, false)), v, false),
        Heard::Show(Pill::Volume(volume(80, false))),
        "both in one message: the sink"
    );
}

#[test]
fn a_default_source_switch_shows_nothing_and_starts_its_grace() {
    let (mut w, late) = settled_watch();
    let webcam = |p: u8, muted: bool| SoundState {
        source: Some(volume(p, muted)),
        source_name: device("alsa_input.webcam", "Webcam"),
        ..sound_state(84, false, 0, false)
    };
    assert_eq!(w.sound(Some(&webcam(60, false)), late, false), Heard::Quiet, "no name card for a source");
    assert_eq!(w.sound(Some(&webcam(70, true)), late + millis(500), false), Heard::Quiet, "a flip inside its grace");
    assert_eq!(w.sound(Some(&webcam(80, false)), late + millis(1001), false), Heard::Show(Pill::Mic(volume(80, false))));
}
