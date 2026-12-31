//! Tests of the fixed words a pill is described with in the log.

use crate::osd::pill::Pill;
use crate::osd::pill::describe;
use crate::osd::tests::support::volume;
use alpheus_sources::power::profile::Profile;

#[test]
fn each_pill_is_described_for_the_log() {
    assert_eq!(describe(&Pill::Volume(volume(64, false))), "volume 64%");
    assert_eq!(describe(&Pill::Volume(volume(64, true))), "volume 64% muted");
    assert_eq!(describe(&Pill::Sink { label: "Headset".into(), volume: volume(94, false) }), "default sink changed, 94%");
    assert_eq!(describe(&Pill::Mic(volume(100, true))), "mic 100% muted");
    assert_eq!(describe(&Pill::Brightness(50)), "brightness 50%");
}

#[test]
fn osd_passive_pills_are_described_in_fixed_words() {
    assert_eq!(describe(&Pill::Bluetooth(true)), "bluetooth on");
    assert_eq!(describe(&Pill::Bluetooth(false)), "bluetooth off");
    assert_eq!(describe(&Pill::Dnd(true)), "dnd on");
    assert_eq!(describe(&Pill::Dnd(false)), "dnd off");
    for p in Profile::ALL {
        assert_eq!(describe(&Pill::Profile(p)), "profile changed", "never the profile itself");
    }
}

#[test]
fn layout_and_track_pills_are_described_in_fixed_words() {
    assert_eq!(describe(&Pill::Layout("French (AZERTY)".into())), "layout changed", "never the name");
    assert_eq!(describe(&Pill::Track("Song by Someone".into())), "track changed", "never the title");
    assert_eq!(describe(&Pill::CustomLevel { icon: Some('B'), percent: 70 }), "custom level");
    assert_eq!(describe(&Pill::CustomText { icon: Some('W'), label: "Secret VPN".into(), word: "on".into() }), "custom text");
}
