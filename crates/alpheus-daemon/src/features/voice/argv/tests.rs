use super::*;

fn t(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

#[test]
fn fill_places_whole_elements_only() {
    let out = Path::new("/run/u/alpheus/dictation.wav");
    assert_eq!(
        fill(&t(&["pw-record", "--rate", "16000", "--channels", "1", "{out}"]), Some(out), None, None, None),
        ["pw-record", "--rate", "16000", "--channels", "1", "/run/u/alpheus/dictation.wav"]
    );
    let file = Path::new("/run/u/alpheus/dictation.wav");
    assert_eq!(fill(&t(&["whisper", "-f", "{file}"]), None, Some(file), None, None), ["whisper", "-f", "/run/u/alpheus/dictation.wav"]);
    assert_eq!(
        fill(&t(&["tts", "--speed", "{speed}", "{out}"]), Some(out), None, None, Some(Speed(150))),
        ["tts", "--speed", "1.5", "/run/u/alpheus/dictation.wav"]
    );
    // Inside a longer element, never; a placeholder without a value, as written.
    assert_eq!(fill(&t(&["--out={out}", "{file}"]), Some(out), None, None, None), ["--out={out}", "{file}"]);
}

#[test]
fn fill_places_dir() {
    let dir = Path::new("/run/u/alpheus/voice-reading");
    assert_eq!(fill(&t(&["tts", "--dir", "{dir}"]), None, None, Some(dir), None), ["tts", "--dir", "/run/u/alpheus/voice-reading"]);
    assert_eq!(
        fill(&t(&["tts", "--dir={dir}", "{dir}"]), None, None, None, None),
        ["tts", "--dir={dir}", "{dir}"],
        "whole elements, with a value"
    );
    assert_eq!(fill(&t(&["tts", "--dir={dir}"]), None, None, Some(dir), None), ["tts", "--dir={dir}"]);
}
