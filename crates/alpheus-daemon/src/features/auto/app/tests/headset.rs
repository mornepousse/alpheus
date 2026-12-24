//! The glue of smart audio: a sound message and real players (an `Mpris` over a fake outbox) through
//! the machine, `carry_out` and the player control, as `auto_feed` and `map_auto` do.

use crate::features::auto::app::{Ask, AutoApp, Ctx, carry_out, hear};
use alpheus_bar::state::msg::Msg;
use alpheus_common::exec::fake::FakeExecutor;
use alpheus_config::bar::bar_config::BarConfig;
use alpheus_config::modules::media_config::MediaConfig;
use alpheus_session_bus::codec::reply::Reply;
use alpheus_session_bus::codec::signal::Signal;
use alpheus_session_bus::follow::mpris::Mpris;
use alpheus_session_bus::wire::call::Call;
use alpheus_session_bus::wire::call::call_id::CallId;
use alpheus_session_bus::wire::messages::testing::FakeOutbox;
use alpheus_shield::auto::headset::HeadsetPause;
use alpheus_sources::session::players::Players;
use alpheus_sources::sound::device_name::DeviceName;
use alpheus_sources::sound::sound_state::SoundState;
use alpheus_vocab::media::control::Control;
use std::time::Duration;
use std::time::Instant;

const HEADSET: &str = "bluez_output.00_11_22_33_44_55.1";

fn sound(node: Option<&str>) -> Msg {
    Msg::Sound(Some(SoundState { sink_name: node.map(|n| DeviceName { node: n.into(), label: "Sink".into() }), ..SoundState::default() }))
}

fn props(status: &str) -> Vec<(String, alpheus_sources::session::value::Value)> {
    use alpheus_sources::session::value::Value;
    vec![
        ("PlaybackStatus".into(), Value::Str(status.into())),
        ("CanPlay".into(), Value::Bool(true)),
        ("CanPause".into(), Value::Bool(true)),
    ]
}

fn id(out: &FakeOutbox, call: &Call) -> CallId {
    out.calls.iter().rev().find(|(_, c)| c == call).map(|(id, _)| *id).expect("asked")
}

/// A player of `name` that arrives as `unique`, in `status`.
fn arrive(m: &mut Mpris, out: &mut FakeOutbox, name: &str, unique: &str, status: &str) {
    let owner = Signal::NameOwnerChanged { name: name.into(), old: String::new(), new: unique.into() };
    assert!(m.signal(out, &owner));
    let all = id(out, &Call::PlayerGetAll { dest: unique.into() });
    m.answer(out, all, Ok(Reply::Props(props(status))));
    let who = id(out, &Call::PlayerIdentity { dest: unique.into() });
    m.answer(out, who, Ok(Reply::Text("Player".into())));
}

fn headset_config() -> BarConfig {
    let mut c = BarConfig::default();
    c.auto.headset_pause = true;
    c
}

/// What `auto_feed` and `map_auto` do with one sound message: `hear` over the real players, then the
/// orders through `carry_out`, a player's to its connection.
fn hear_msg(auto: &mut AutoApp, mpris: &mut Mpris, out: &mut FakeOutbox, exec: &FakeExecutor, m: &Msg, now: Instant) {
    let Msg::Sound(s) = m else { panic!("a sound message") };
    let headset = auto.headset.as_mut().expect("smart audio is on");
    let orders = hear(headset, s.as_ref(), now, |f| read_players(mpris, f));
    for (unique, control) in carry_out(exec, orders, true).into_iter().filter_map(|ask| match ask {
        Ask::Player { unique, control } => Some((unique, control)),
        _ => None,
    }) {
        mpris.control_player(out, &unique, control);
    }
}

/// Lends the consumer's players to `f`, as the root's closure does.
fn read_players(mpris: &mut Mpris, f: &mut dyn FnMut(&Players)) {
    f(mpris.players());
}

fn controls(out: &FakeOutbox) -> Vec<(String, Control)> {
    out.sent
        .iter()
        .filter_map(|c| match c {
            Call::PlayerControl { dest, member } => Some((dest.clone(), *member)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_key_alone_holds_the_machine() {
    assert!(AutoApp::new(&BarConfig::default()).headset.is_none());
    let auto = AutoApp::new(&headset_config());
    assert!(auto.headset.is_some() && !auto.idle());
}

#[test]
fn a_headset_leaving_sends_pause_to_each_playing_player() {
    let (exec, mut auto, mut out) = (FakeExecutor::new(), AutoApp::new(&headset_config()), FakeOutbox::default());
    let mut mpris = Mpris::start_logged(&mut out, &MediaConfig::default(), |_| {});
    arrive(&mut mpris, &mut out, "org.mpris.MediaPlayer2.tidewave", ":1.7", "Playing");
    arrive(&mut mpris, &mut out, "org.mpris.MediaPlayer2.lanternfm", ":1.8", "Playing");
    arrive(&mut mpris, &mut out, "org.mpris.MediaPlayer2.mpv", ":1.9", "Paused");
    out.sent.clear();
    let now = Instant::now();
    hear_msg(&mut auto, &mut mpris, &mut out, &exec, &sound(Some(HEADSET)), now);
    assert!(controls(&out).is_empty(), "the headset arriving pauses nothing");
    hear_msg(&mut auto, &mut mpris, &mut out, &exec, &sound(None), now);
    assert_eq!(controls(&out), [(":1.7".to_string(), Control::Pause), (":1.8".to_string(), Control::Pause)]);
    assert!(exec.calls().is_empty(), "MPRIS, not a command");
    // The second PipeWire signal of the same departure: another node is the default.
    hear_msg(&mut auto, &mut mpris, &mut out, &exec, &sound(Some("alsa_output.pci-0000_00_1f.3.analog-stereo")), now);
    assert_eq!(controls(&out).len(), 2, "nothing more");
}

#[test]
fn the_headset_back_sends_play_to_the_players_alpheus_paused() {
    let (exec, mut auto, mut out) = (FakeExecutor::new(), AutoApp::new(&headset_config()), FakeOutbox::default());
    let mut mpris = Mpris::start_logged(&mut out, &MediaConfig::default(), |_| {});
    arrive(&mut mpris, &mut out, "org.mpris.MediaPlayer2.tidewave", ":1.7", "Playing");
    let now = Instant::now();
    hear_msg(&mut auto, &mut mpris, &mut out, &exec, &sound(Some(HEADSET)), now);
    hear_msg(&mut auto, &mut mpris, &mut out, &exec, &sound(None), now);
    // The player's echo of the pause.
    let echo = Signal::PlayerProps {
        sender: ":1.7".into(),
        changed: vec![("PlaybackStatus".into(), alpheus_sources::session::value::Value::Str("Paused".into()))],
        invalidated: vec![],
    };
    assert!(mpris.signal(&mut out, &echo));
    out.sent.clear();
    hear_msg(&mut auto, &mut mpris, &mut out, &exec, &sound(Some(HEADSET)), now + Duration::from_secs(120));
    assert_eq!(controls(&out), [(":1.7".to_string(), Control::Play)]);
}

#[test]
fn a_volume_drag_never_reads_the_players() {
    let mut headset = HeadsetPause::new();
    let now = Instant::now();
    let reads = std::cell::Cell::new(0);
    let read = |_: &mut dyn FnMut(&Players)| reads.set(reads.get() + 1);
    let Msg::Sound(headset_default) = sound(Some(HEADSET)) else { panic!("a sound message") };
    assert!(hear(&mut headset, headset_default.as_ref(), now, read).is_empty(), "the headset arriving");
    assert_eq!(reads.get(), 1, "the address moved");
    for _ in 0..3 {
        hear(&mut headset, headset_default.as_ref(), now, |_| reads.set(reads.get() + 1));
    }
    assert_eq!(reads.get(), 1, "the same default again, whatever its volume: no read");
}

#[test]
fn with_no_media_consumer_the_machine_still_sees_the_sink() {
    let mut headset = HeadsetPause::new();
    let now = Instant::now();
    let Msg::Sound(arrives) = sound(Some(HEADSET)) else { panic!("a sound message") };
    assert!(hear(&mut headset, arrives.as_ref(), now, |_| {}).is_empty());
    assert!(!headset.moves(arrives.as_ref()), "the sink was taken in");
}

#[test]
fn without_smart_audio_a_sound_message_costs_nothing() {
    let mut auto = AutoApp::new(&BarConfig::default());
    assert!(auto.headset.take().is_none(), "no machine, so `auto_feed` skips the players' read");
    assert!(auto.feed(&sound(None), &Ctx::default()).is_empty());
}
