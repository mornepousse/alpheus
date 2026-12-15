use super::*;
use crate::config::BarConfig;

fn voice(text: &str) -> Result<VoiceConfig, String> {
    BarConfig::from_text(text).map(|c| c.voice)
}

fn err(text: &str) -> String {
    voice(text).unwrap_err()
}

const SPEC: &str = r#"
[voice]
tts    = ["pocket-tts-stdin", "--voice", "estelle", "--out", "{out}", "--speed", "{speed}"]
player = ["pw-play", "{file}"]
speed  = 1.5
lexicon = "~/.config/alpheus/lexicon.txt"
stt    = ["whisper-cli", "-m", "/path/ggml-base-q5_1.bin", "-l", "fr", "-nt", "-np", "-f", "{file}"]
record = ["pw-record", "--rate", "16000", "--channels", "1", "{out}"]
type   = ["wtype", "-"]
max_seconds = 60
"#;

fn argv(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

#[test]
fn absent_table_is_off() {
    let c = voice("").unwrap();
    assert!(!c.reads());
    assert!(!c.dictates());
    assert_eq!(c.player, argv(&["pw-play", "{file}"]));
    assert_eq!(c.record, argv(&["pw-record", "--rate", "16000", "--channels", "1", "{out}"]));
    assert_eq!(c.typer, argv(&["wtype", "-"]));
    assert!(c.lexicon.is_empty());
    assert_eq!(c.speed, Speed(100));
    assert_eq!(c.max_seconds, 60);
}

#[test]
fn the_spec_block_parses() {
    let c = voice(SPEC).unwrap();
    assert!(c.reads() && c.dictates());
    assert_eq!(c.speed_at(), SpeedAt::Engine);
    assert_eq!(c.speed.text(), "1.5");
}

#[test]
fn speed_goes_where_its_placeholder_is() {
    let c = voice("[voice]\ntts = [\"t\", \"{out}\"]\nplayer = [\"p\", \"{file}\", \"{speed}\"]\n").unwrap();
    assert_eq!(c.speed_at(), SpeedAt::Player);
    let c = voice("[voice]\ntts = [\"t\", \"{out}\"]\n").unwrap();
    assert_eq!(c.speed_at(), SpeedAt::Nowhere);
}

#[test]
fn errors_name_the_key() {
    let cases: &[(&str, &str)] = &[
        ("tts = [\"x\"]", "voice.tts: \"{out}\" or \"{dir}\" must be there, exactly once"),
        ("tts = [\"x\", \"{out}\", \"{dir}\"]", "voice.tts: \"{out}\" or \"{dir}\" must be there, exactly once"),
        ("tts = [\"x\", \"{dir}\", \"{dir}\"]", "voice.tts: \"{dir}\" must be there at most 1 time"),
        ("tts = [\"x\", \"{dir}\", \"{speed}\"]", "voice.tts: \"{speed}\" goes in voice.player when tts takes \"{dir}\""),
        ("player = [\"p\", \"{file}\", \"{dir}\"]", "voice.player: \"{dir}\" is not accepted here"),
        ("stt = [\"s\", \"{file}\", \"{dir}\"]", "voice.stt: \"{dir}\" is not accepted here"),
        ("record = [\"r\", \"{out}\", \"{dir}\"]", "voice.record: \"{dir}\" is not accepted here"),
        ("type = [\"w\", \"{dir}\"]", "voice.type: \"{dir}\" is not accepted here"),
        ("tts = [\"x\", \"{out}\", \"{file}\"]", "voice.tts: \"{file}\" is not accepted here"),
        (
            "tts = [\"x\", \"{out}\", \"{speed}\"]\nplayer = [\"p\", \"{file}\", \"{speed}\"]",
            "voice.tts and voice.player: \"{speed}\" in one of them only",
        ),
        ("player = [\"p\"]", "voice.player: \"{file}\" must be there exactly once"),
        ("stt = [\"s\"]", "voice.stt: \"{file}\" must be there exactly once"),
        ("record = [\"r\"]", "voice.record: \"{out}\" must be there exactly once"),
        ("type = [\"wtype\", \"{file}\"]", "voice.type: \"{file}\" is not accepted here"),
        ("speed = 0.4", "voice.speed: 0.5 to 3.0"),
        ("speed = 3.25", "voice.speed: 0.5 to 3.0"),
        ("max_seconds = 4", "voice.max_seconds: 5 to 300"),
        ("max_seconds = 301", "voice.max_seconds: 5 to 300"),
        ("lexicon = \"rel/path\"", "voice.lexicon: must be an absolute path (\"/…\" or \"~/…\")"),
        ("tts = [\" \", \"{out}\"]", "voice.tts: the program is blank"),
        ("tts = [\"x\", \"{out}\"]\nplayer = []", "voice.player: must not be empty while read aloud is on"),
        ("stt = [\"s\", \"{file}\"]\nrecord = []", "voice.record: must not be empty while dictation is on"),
    ];
    for (body, want) in cases {
        assert_eq!(err(&format!("[voice]\n{body}\n")), *want, "{body}");
    }
}

#[test]
fn speed_steps_and_text() {
    assert_eq!(Speed(300).step(true), Speed(300));
    assert_eq!(Speed(50).step(false), Speed(50));
    assert_eq!(Speed(100).step(true).text(), "1.25");
    assert_eq!(Speed(150).text(), "1.5");
    assert_eq!(Speed(100).text(), "1.0");
}

#[test]
fn the_bounds_are_inclusive_and_an_unused_engine_may_be_empty() {
    for body in ["speed = 0.5", "speed = 3.0", "max_seconds = 5", "max_seconds = 300"] {
        assert!(BarConfig::from_text(&format!("[voice]\n{body}\n")).is_ok(), "{body}");
    }
    for body in ["player = []", "record = []", "type = []"] {
        assert!(BarConfig::from_text(&format!("[voice]\n{body}\n")).is_ok(), "{body}: off halves need none");
    }
    let on = "tts = [\"x\", \"{out}\"]\nstt = [\"s\", \"{file}\"]\ntype = []\n";
    assert!(BarConfig::from_text(&format!("[voice]\n{on}")).is_ok(), "type = [] always copies");
}

#[test]
fn a_bad_voice_table_is_reported_before_the_timer_and_the_bindings() {
    let e = BarConfig::from_text("[voice]\nspeed = 0.1\n[timer]\ncountdown = 0\n").unwrap_err();
    assert_eq!(e, "voice.speed: 0.5 to 3.0");
}

#[test]
fn a_fed_engine_parses() {
    let c = voice("[voice]\ntts = [\"pocket-tts\", \"--dir\", \"{dir}\"]\nplayer = [\"pw-play\", \"{file}\", \"--rate\", \"{speed}\"]\n")
        .unwrap();
    assert_eq!(c.feed(), Feed::Lines);
    assert_eq!(c.speed_at(), SpeedAt::Player);
    let c = voice(SPEC).unwrap();
    assert_eq!(c.feed(), Feed::PerSentence);
    assert_eq!(voice("").unwrap().feed(), Feed::PerSentence, "off: the default form");
}
