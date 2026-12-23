use super::*;
use alpheus_config::config::BarConfig;

fn config(text: &str) -> VoiceConfig {
    BarConfig::from_text(text).map(|c| c.voice).unwrap()
}

const WITH_VOICES: &str = "[voice]\ntts = [\"eng\", \"--voice\", \"{voice}\", \"--out\", \"{out}\", \"--speed\", \"{speed}\"]\n\
    voices = [{ name = \"Alpha\", value = \"voices/alpha.wav\" }, { name = \"Beta\", value = \"voices/beta.wav\" }]\nspeed = 1.5\n";

#[test]
fn bad_state_leaves_the_value_unset() {
    let cases: &[(&[u8], Saved)] = &[
        (b"", Saved::default()),
        (b"garbage", Saved::default()),
        (b"speed=49\n", Saved::default()),
        (b"speed=301\n", Saved::default()),
        (b"speed=152\n", Saved::default()),
        (b"speed=\n", Saved::default()),
        (b"speed=-5\n", Saved::default()),
        (b"speed=150\nvoice=\xff\xfe\n", Saved { speed: Some(Speed(150)), voice: None }),
        (b"speed=150\nvoice=A\x07B\n", Saved { speed: Some(Speed(150)), voice: None }),
        (b"mood=calm\nspeed=200\nnoequals\nvoice=Beta\n", Saved { speed: Some(Speed(200)), voice: Some("Beta".into()) }),
        (b"voice=Beta", Saved { speed: None, voice: Some("Beta".into()) }),
    ];
    for (bytes, want) in cases {
        assert_eq!(parse(bytes), *want, "{:?}", String::from_utf8_lossy(bytes));
    }
}

#[test]
fn print_and_parse_agree() {
    assert_eq!(print(Some(Speed(150)), Some("Alpha")), "speed=150\nvoice=Alpha\n");
    assert_eq!(print(None, Some("Alpha")), "voice=Alpha\n");
    assert_eq!(print(Some(Speed(50)), None), "speed=50\n");
    for (speed, voice) in [(Some(Speed(300)), Some("Développeuse")), (None, None), (Some(Speed(75)), None)] {
        assert_eq!(parse(print(speed, voice).as_bytes()), Saved { speed, voice: voice.map(str::to_string) });
    }
}

#[test]
fn precedence_of_speed_and_voice() {
    let c = config(WITH_VOICES);
    let none = Held::from(&Saved::default(), &c);
    assert_eq!((none.speed(&c), none.voice(&c), none.stale), (Speed(150), Some(0), false));
    let saved = Held::from(&Saved { speed: Some(Speed(200)), voice: Some("Beta".into()) }, &c);
    assert_eq!((saved.speed(&c), saved.voice(&c), saved.stale), (Speed(200), Some(1), false));
    let gone = Held::from(&Saved { speed: None, voice: Some("Gone".into()) }, &c);
    assert_eq!((gone.voice(&c), gone.stale), (Some(0), true), "the first voice, and said");
    let plain = config("[voice]\ntts = [\"e\", \"{out}\"]\n");
    let held = Held::from(&Saved { speed: None, voice: Some("Gone".into()) }, &plain);
    assert_eq!((held.voice(&plain), held.stale), (None, false), "no voices: nothing to be stale about");
}

#[test]
fn a_fixed_speed_ignores_both_speeds() {
    let c = config("[voice]\ntts = [\"e\", \"{out}\"]\nspeed = 2.0\n");
    let held = Held::from(&Saved { speed: Some(Speed(150)), voice: None }, &c);
    for h in [&Held::default(), &held] {
        let VoiceBody::On(s) = body(&c, h, None) else { panic!("on") };
        assert_eq!(s.speed_at, SpeedPlace::Nowhere);
    }
}

#[test]
fn the_body_says_where_each_value_comes_from() {
    let c = config(WITH_VOICES);
    let VoiceBody::On(s) = body(&c, &Held::default(), Some(Path::new("/l.txt"))) else { panic!("on") };
    assert_eq!((s.speed, s.speed_saved, s.speed_at), (150, false, SpeedPlace::Engine));
    assert_eq!(s.voice, Some(VoicePick { index: 0, from: VoiceFrom::Config }));
    assert_eq!((s.lexicon.as_deref(), s.voices.as_slice()), (Some("/l.txt"), ["Alpha".to_string(), "Beta".to_string()].as_slice()));
    let saved = Held { speed: Some(Speed(200)), voice: Some(1), stale: false };
    let VoiceBody::On(s) = body(&c, &saved, None) else { panic!("on") };
    assert_eq!((s.speed, s.speed_saved, s.voice), (200, true, Some(VoicePick { index: 1, from: VoiceFrom::Saved })));
    let stale = Held { speed: None, voice: None, stale: true };
    let VoiceBody::On(s) = body(&c, &stale, None) else { panic!("on") };
    assert_eq!(s.voice, Some(VoicePick { index: 0, from: VoiceFrom::Stale }));
    assert!(alpheus_common::wire::voice::encode(&body(&c, &stale, None)).is_ok(), "the body is one the wire accepts");
}

#[test]
fn a_configured_speed_off_the_fives_is_shown_to_the_nearest_five() {
    let c = config("[voice]\ntts = [\"e\", \"{out}\", \"{speed}\"]\nspeed = 1.33\n");
    let VoiceBody::On(s) = body(&c, &Held::default(), None) else { panic!("on") };
    assert_eq!(s.speed, 135);
    assert!(alpheus_common::wire::voice::encode(&body(&c, &Held::default(), None)).is_ok());
}

#[test]
fn the_body_says_reads_no_when_off() {
    let c = config("");
    assert_eq!(body(&c, &Held::default(), None), VoiceBody::Off);
}
