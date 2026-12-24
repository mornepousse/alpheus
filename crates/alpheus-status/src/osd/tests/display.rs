//! Tests of the OSD's state: the card it knows is shown, the pill's deadline, and the backlight's level.

use crate::osd::display::Osd;
use crate::osd::display::timeout;
use crate::osd::heard::Heard;
use crate::osd::pill::Pill;
use crate::osd::tests::support::device;
use crate::osd::tests::support::millis;
use crate::osd::tests::support::sound_state;
use crate::osd::tests::support::volume;
use alpheus_common::radios::sysfs::parse_level;
use alpheus_config::notify::osd_config::OsdConfig;
use alpheus_sources::backlight::brightness_percent;
use alpheus_sources::sound::sound_state::SoundState;
use std::time::Duration;
use std::time::Instant;

/// `Osd::sound` tells the rules when the sink's card is on screen: a switch inside the grace
/// updates it then, and only then (another pill shown, or the card past its deadline: quiet).
#[test]
fn the_osd_knows_when_the_card_is_shown() {
    let t0 = Instant::now();
    let timeout = timeout(&OsdConfig::default());
    let a = SoundState { sink_name: device("a", "A"), ..sound_state(40, false, 100, false) };
    let b = SoundState { sink_name: device("b", "B"), ..sound_state(30, false, 100, false) };
    let c = SoundState { sink_name: device("c", "C"), ..sound_state(20, false, 100, false) };
    let mut o = Osd::default();
    assert_eq!(o.sound(Some(&sound_state(84, false, 100, false)), t0), Heard::Baseline);
    let late = t0 + Duration::from_secs(5);
    let Heard::Show(card) = o.sound(Some(&a), late) else { panic!("A's card") };
    o.show(card, late, timeout);
    assert_eq!(o.sound(Some(&b), late + millis(400)), Heard::Show(Pill::Sink { label: "B".into(), volume: volume(30, false) }));
    o.show(Pill::Brightness(50), late + millis(500), timeout);
    assert_eq!(o.sound(Some(&c), late + millis(600)), Heard::Quiet, "the brightness shows, not a card");
    let mut o = Osd::default();
    assert_eq!(o.sound(Some(&sound_state(84, false, 100, false)), t0), Heard::Baseline);
    let Heard::Show(card) = o.sound(Some(&a), late) else { panic!("A's card") };
    o.show(card, late, millis(300));
    assert_eq!(o.sound(Some(&b), late + millis(300)), Heard::Quiet, "the card's deadline reached: no longer shown");
}

#[test]
fn the_pill_goes_at_its_deadline_and_each_change_moves_it() {
    let t0 = Instant::now();
    let timeout = timeout(&OsdConfig::default());
    assert_eq!(timeout, millis(1300));
    let mut o = Osd::default();
    assert_eq!((o.shown(), o.deadline()), (None, None), "nothing at rest");
    o.show(Pill::Volume(volume(50, false)), t0, timeout);
    assert_eq!(o.deadline(), Some(t0 + millis(1300)));
    assert!(!o.expire(t0 + millis(1299)));
    o.show(Pill::Volume(volume(55, false)), t0 + millis(1000), timeout);
    assert_eq!(o.shown(), Some(&Pill::Volume(volume(55, false))), "replaced, one pill");
    assert!(!o.expire(t0 + millis(1300)), "the old deadline is gone");
    assert!(o.expire(t0 + millis(2300)), "at exactly the new one");
    assert_eq!((o.shown(), o.deadline()), (None, None));
    assert!(!o.expire(t0 + millis(9000)), "nothing left to hide");
    o.show(Pill::Brightness(10), t0, timeout);
    o.hide();
    assert_eq!(o.shown(), None);
}

#[test]
fn the_backlight_level_is_a_small_integer_or_nothing() {
    assert_eq!(parse_level("19393\n"), Some(19393));
    assert_eq!(parse_level(" 7 "), Some(7));
    assert_eq!(parse_level("4294967295"), Some(u32::MAX));
    for bad in ["", "\n", "-1", "+5", "12a", "1 2", "4294967296", "12345678901", "１２"] {
        assert_eq!(parse_level(bad), None, "{bad:?}");
    }
    assert_eq!(brightness_percent("9696\n", "19393\n"), Some(50));
    assert_eq!(brightness_percent("0\n", "19393\n"), Some(0));
    assert_eq!(brightness_percent("19393\n", "19393\n"), Some(100));
    assert_eq!(brightness_percent("20000\n", "19393\n"), Some(100), "past the maximum: full, never 103");
    assert_eq!(brightness_percent("5\n", "0\n"), None, "a zero maximum");
    assert_eq!(brightness_percent("x\n", "100\n"), None);
    assert_eq!(brightness_percent("50\n", "lots\n"), None);
}
