use super::address::bt_address;
use super::*;
use alpheus_sources::session::players::status::Status;
use alpheus_sources::session::value::Value;
use alpheus_sources::sound::device_name::DeviceName;

const HEADSET: &str = "bluez_output.00_11_22_33_44_55.1";
const OTHER_HEADSET: &str = "bluez_output.66_77_88_99_AA_BB.1";
const SPEAKERS: &str = "alsa_output.pci-0000_00_1f.3.analog-stereo";

#[expect(clippy::unnecessary_wraps, reason = "a fixture for the `Option` field the tests compare")]
fn sink(node: Option<&str>) -> Option<SoundState> {
    Some(SoundState { sink_name: node.map(|n| DeviceName { node: n.into(), label: "Sink".into() }), ..SoundState::default() })
}

/// The state of a batch that removed the Bluetooth output `departed` and moved the default to `node`.
#[expect(clippy::unnecessary_wraps, reason = "a fixture for the `Option` field the tests compare")]
fn sink_after_removal(node: &str, departed: &str) -> Option<SoundState> {
    Some(SoundState { departed: Some(departed.into()), ..sink(Some(node)).unwrap() })
}

fn props(entries: &[(&str, Value)]) -> Vec<(String, Value)> {
    entries.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()
}

fn set(p: &mut Players, unique: &str, key: &str, v: Value) {
    p.apply(unique, &props(&[(key, v)]), &[]);
}

fn status(p: &mut Players, unique: &str, s: &str) {
    set(p, unique, "PlaybackStatus", Value::Str(s.into()));
}

/// Two players playing (:1.7, :1.8) and one paused (:1.9).
fn players() -> Players {
    let mut p = Players::default();
    for (name, unique, s) in [("tidewave", ":1.7", "Playing"), ("lanternfm", ":1.8", "Playing"), ("mpv", ":1.9", "Paused")] {
        assert!(p.add(format!("org.mpris.MediaPlayer2.{name}"), unique.into()));
        status(&mut p, unique, s);
        set(&mut p, unique, "CanPause", Value::Bool(true));
        set(&mut p, unique, "CanPlay", Value::Bool(true));
    }
    p
}

fn pause(uniques: &[&str]) -> Vec<(String, Control)> {
    uniques.iter().map(|u| (u.to_string(), Control::Pause)).collect()
}

fn play(uniques: &[&str]) -> Vec<(String, Control)> {
    uniques.iter().map(|u| (u.to_string(), Control::Play)).collect()
}

/// The headset is the default, then leaves at `t0`: the two playing players are paused, as the glue
/// would see them afterwards.
fn left(t0: Instant) -> (HeadsetPause, Players) {
    let mut h = HeadsetPause::new();
    let mut p = players();
    assert!(h.sound(sink(Some(HEADSET)).as_ref(), &p, t0).is_empty());
    assert_eq!(h.sound(sink(None).as_ref(), &p, t0), pause(&[":1.7", ":1.8"]));
    // The echo of alpheus's own pause.
    status(&mut p, ":1.7", "Paused");
    status(&mut p, ":1.8", "Paused");
    (h, p)
}

#[test]
fn bt_address_parses_only_bluez_outputs() {
    assert_eq!(bt_address(HEADSET), Some([0x00, 0x11, 0x22, 0x33, 0x44, 0x55]));
    assert_eq!(bt_address("bluez_output.aa_bB_cc_DD_ee_FF.a2dp-sink"), Some([0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff]));
    for not in [
        SPEAKERS,
        "bluez_input.00_11_22_33_44_55.0",
        "bluez_output.00_11_22_33_44.1",
        "bluez_output.00_11_22_33_44_55_66.1",
        "bluez_output.00_11_22_33_44_5G.1",
        "bluez_output.00:11:22:33:44:55.1",
        "bluez_output.00_11_22_33_44_55x",
        "bluez_output.",
        "",
    ] {
        assert_eq!(bt_address(not), None, "{not:?}");
    }
}

#[test]
fn leaving_pauses_every_playing_player() {
    // `left` asserts the two `Pause` orders (the paused one gets none); the memory holds those two.
    let (h, _) = left(Instant::now());
    assert_eq!(h.held.map(|x| x.players.len()), Some(2));
}

#[test]
fn the_second_signal_pauses_nothing_more() {
    let t0 = Instant::now();
    let (mut h, p) = left(t0);
    assert!(h.sound(sink(Some(SPEAKERS)).as_ref(), &p, t0).is_empty(), "node gone, then the default switched");
}

#[test]
fn a_switch_by_hand_with_the_headset_there_pauses_nothing() {
    let mut h = HeadsetPause::new();
    let p = players();
    let now = Instant::now();
    h.sound(sink(Some(HEADSET)).as_ref(), &p, now);
    assert!(h.sound(sink(Some(SPEAKERS)).as_ref(), &p, now).is_empty());
    assert!(h.held.is_none());
    // Nor another headset's departure in the same batch: it is not the one that was the default.
    let mut h = HeadsetPause::new();
    h.sound(sink(Some(HEADSET)).as_ref(), &p, now);
    assert!(h.sound(sink_after_removal(SPEAKERS, OTHER_HEADSET).as_ref(), &p, now).is_empty());
    // Back by hand within the window: nothing was paused, nothing to resume.
    assert!(h.sound(sink(Some(HEADSET)).as_ref(), &p, now).is_empty());
}

#[test]
fn a_disconnect_batched_with_the_switch_pauses() {
    let mut h = HeadsetPause::new();
    let p = players();
    let now = Instant::now();
    h.sound(sink(Some(HEADSET)).as_ref(), &p, now);
    assert_eq!(h.sound(sink_after_removal(SPEAKERS, HEADSET).as_ref(), &p, now), pause(&[":1.7", ":1.8"]));
    assert!(h.held.is_some());
}

#[test]
fn a_disconnect_batched_with_a_switch_to_another_headset_pauses_and_the_return_resumes() {
    let t0 = Instant::now();
    let mut h = HeadsetPause::new();
    let mut p = players();
    h.sound(sink(Some(HEADSET)).as_ref(), &p, t0);
    // A leaves and the default goes to B in one batch.
    assert_eq!(h.sound(sink_after_removal(OTHER_HEADSET, HEADSET).as_ref(), &p, t0), pause(&[":1.7", ":1.8"]));
    status(&mut p, ":1.7", "Paused");
    status(&mut p, ":1.8", "Paused");
    // B, still connected, to A by hand: A is the default again, the players play.
    assert_eq!(h.sound(sink(Some(HEADSET)).as_ref(), &p, t0 + Duration::from_secs(60)), play(&[":1.7", ":1.8"]));
}

#[test]
fn a_player_that_cannot_pause_is_not_held() {
    let t0 = Instant::now();
    let mut h = HeadsetPause::new();
    let mut p = players();
    set(&mut p, ":1.8", "CanPause", Value::Bool(false));
    h.sound(sink(Some(HEADSET)).as_ref(), &p, t0);
    assert_eq!(h.sound(sink(None).as_ref(), &p, t0), pause(&[":1.7"]));
    assert_eq!(h.held.as_ref().map(|x| x.players.len()), Some(1), "only the one that was paused is held");
}

#[test]
fn moves_only_when_the_default_address_does() {
    let mut h = HeadsetPause::new();
    let p = players();
    let now = Instant::now();
    assert!(!h.moves(sink(Some(SPEAKERS)).as_ref()), "a wired default, a volume drag");
    assert!(!h.moves(None), "nothing remembered");
    assert!(h.moves(sink(Some(HEADSET)).as_ref()));
    h.sound(sink(Some(HEADSET)).as_ref(), &p, now);
    assert!(!h.moves(sink(Some(HEADSET)).as_ref()), "the same headset: a volume drag");
    assert!(h.moves(sink(None).as_ref()));
    assert!(h.moves(None), "the source down forgets the headset");
}

#[test]
fn back_within_the_window_resumes() {
    let t0 = Instant::now();
    let (mut h, mut p) = left(t0);
    h.sound(sink(Some(SPEAKERS)).as_ref(), &p, t0 + Duration::from_secs(5));
    let back = t0 + Duration::from_secs(599);
    assert_eq!(h.sound(sink(Some(HEADSET)).as_ref(), &p, back), play(&[":1.7", ":1.8"]));
    assert!(h.held.is_none(), "the memory is cleared");
    status(&mut p, ":1.7", "Playing");
    assert_eq!(h.sound(sink(None).as_ref(), &p, back), pause(&[":1.7"]), "and a new leave is a new pause");
}

#[test]
fn no_resume_after_ten_minutes() {
    let t0 = Instant::now();
    let (mut h, p) = left(t0);
    assert!(h.sound(sink(Some(HEADSET)).as_ref(), &p, t0 + Duration::from_secs(601)).is_empty());
    assert!(h.held.is_none(), "forgotten for good");
}

#[test]
fn no_resume_after_a_hand_change() {
    let t0 = Instant::now();
    let (mut h, mut p) = left(t0);
    // The user played :1.7 and paused it again: two more changes, so alpheus does not own its state.
    status(&mut p, ":1.7", "Playing");
    status(&mut p, ":1.7", "Paused");
    assert_eq!(h.sound(sink(Some(HEADSET)).as_ref(), &p, t0 + Duration::from_secs(60)), play(&[":1.8"]));
}

#[test]
fn a_player_that_plays_again_or_is_gone_is_not_resumed() {
    let t0 = Instant::now();
    let (mut h, mut p) = left(t0);
    status(&mut p, ":1.7", "Playing");
    assert!(p.remove_unique(":1.8"));
    assert!(h.sound(sink(Some(HEADSET)).as_ref(), &p, t0 + Duration::from_secs(60)).is_empty());
}

#[test]
fn a_new_title_since_is_a_hand_change() {
    let t0 = Instant::now();
    let (mut h, mut p) = left(t0);
    set(&mut p, ":1.8", "Metadata", Value::Map(vec![("xesam:title".into(), Value::Str("Night Ferry".into()))]));
    assert_eq!(h.sound(sink(Some(HEADSET)).as_ref(), &p, t0 + Duration::from_secs(60)), play(&[":1.7"]));
}

#[test]
fn another_headset_resumes_nothing() {
    let t0 = Instant::now();
    let (mut h, p) = left(t0);
    assert!(h.sound(sink(Some(OTHER_HEADSET)).as_ref(), &p, t0 + Duration::from_secs(30)).is_empty());
    assert!(h.held.is_none(), "and the memory of the first is cleared");
    assert!(h.sound(sink(Some(HEADSET)).as_ref(), &p, t0 + Duration::from_secs(40)).is_empty(), "so it resumes nothing when it is back");
}

#[test]
fn the_source_down_forgets() {
    let t0 = Instant::now();
    let (mut h, p) = left(t0);
    assert!(h.sound(None, &p, t0 + Duration::from_secs(5)).is_empty());
    assert!(h.sound(sink(Some(HEADSET)).as_ref(), &p, t0 + Duration::from_secs(10)).is_empty());
}

#[test]
fn a_wired_sink_is_never_watched() {
    let mut h = HeadsetPause::new();
    let p = players();
    let now = Instant::now();
    assert!(h.sound(sink(Some(SPEAKERS)).as_ref(), &p, now).is_empty());
    assert!(h.sound(sink(None).as_ref(), &p, now).is_empty(), "the default going away");
    assert!(h.sound(sink(Some("alsa_output.usb-Dock.analog-stereo")).as_ref(), &p, now).is_empty());
    assert!(h.held.is_none());
}

#[test]
fn a_headset_leaving_with_nothing_playing_orders_nothing_and_holds_nothing() {
    let mut h = HeadsetPause::new();
    let mut p = players();
    status(&mut p, ":1.7", "Paused");
    status(&mut p, ":1.8", "Stopped");
    let now = Instant::now();
    h.sound(sink(Some(HEADSET)).as_ref(), &p, now);
    assert!(h.sound(sink(None).as_ref(), &p, now).is_empty());
    assert!(h.held.is_none());
    assert_eq!(p.get(":1.8").map(|x| x.status), Some(Status::Stopped));
}

#[test]
fn a_player_still_playing_is_not_sent_play() {
    // Its pause never took (no echo): Play would be a no-op at best, a surprise at worst.
    let t0 = Instant::now();
    let mut h = HeadsetPause::new();
    let p = players();
    h.sound(sink(Some(HEADSET)).as_ref(), &p, t0);
    assert_eq!(h.sound(sink(None).as_ref(), &p, t0), pause(&[":1.7", ":1.8"]));
    assert!(h.sound(sink(Some(HEADSET)).as_ref(), &p, t0 + Duration::from_secs(30)).is_empty());
}
