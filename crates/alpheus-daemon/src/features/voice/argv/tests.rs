use super::*;
use alpheus_config::config::{VoiceConfig, VoiceEntry};

/// `VoiceArg::for_test`: an argument built the only way there is, from a configured entry.
trait ForTest {
    fn for_test(value: &str) -> VoiceArg;
}

impl ForTest for VoiceArg {
    fn for_test(value: &str) -> VoiceArg {
        let voices = vec![VoiceEntry { name: "v".into(), value: value.into() }];
        VoiceConfig { voices, ..VoiceConfig::default() }.voice_arg(0).expect("the entry just set")
    }
}

fn t(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

#[test]
fn fill_places_whole_elements_only() {
    let out = Path::new("/run/u/alpheus/dictation.wav");
    assert_eq!(
        fill(&t(&["pw-record", "--rate", "16000", "--channels", "1", "{out}"]), Some(out), None, None, None, None),
        ["pw-record", "--rate", "16000", "--channels", "1", "/run/u/alpheus/dictation.wav"]
    );
    let file = Path::new("/run/u/alpheus/dictation.wav");
    assert_eq!(
        fill(&t(&["whisper", "-f", "{file}"]), None, Some(file), None, None, None),
        ["whisper", "-f", "/run/u/alpheus/dictation.wav"]
    );
    assert_eq!(
        fill(&t(&["tts", "--speed", "{speed}", "{out}"]), Some(out), None, None, Some(Speed(150)), None),
        ["tts", "--speed", "1.5", "/run/u/alpheus/dictation.wav"]
    );
    // Inside a longer element, never; a placeholder without a value, as written.
    assert_eq!(fill(&t(&["--out={out}", "{file}"]), Some(out), None, None, None, None), ["--out={out}", "{file}"]);
}

#[test]
fn fill_places_dir() {
    let dir = Path::new("/run/u/alpheus/voice-reading");
    assert_eq!(fill(&t(&["tts", "--dir", "{dir}"]), None, None, Some(dir), None, None), ["tts", "--dir", "/run/u/alpheus/voice-reading"]);
    assert_eq!(
        fill(&t(&["tts", "--dir={dir}", "{dir}"]), None, None, None, None, None),
        ["tts", "--dir={dir}", "{dir}"],
        "whole elements, with a value"
    );
    assert_eq!(fill(&t(&["tts", "--dir={dir}"]), None, None, Some(dir), None, None), ["tts", "--dir={dir}"]);
}

#[test]
fn the_voice_reaches_only_its_argument_whole() {
    let dir = Path::new("/r");
    let arg = VoiceArg::for_test("voices/alpha.wav");
    assert_eq!(
        fill(&t(&["eng", "--voice", "{voice}", "--dir", "{dir}"]), None, None, Some(dir), None, Some(&arg)),
        ["eng", "--voice", "voices/alpha.wav", "--dir", "/r"]
    );
    assert_eq!(
        fill(&t(&["eng", "--voice", "{voice}"]), None, None, None, None, None),
        ["eng", "--voice", "{voice}"],
        "no value: as written"
    );
    let spaced = VoiceArg::for_test("a b c.wav");
    assert_eq!(fill(&t(&["eng", "{voice}"]), None, None, None, None, Some(&spaced)), ["eng", "a b c.wav"], "one element");
    assert_eq!(fill(&t(&["eng", "--voice={voice}"]), None, None, None, None, Some(&arg)), ["eng", "--voice={voice}"]);
}
