use super::*;
use crate::features::voice::Note;
use alpheus_common::launcher_ipc::{DictateVerb, ReadVerb};

fn app(text: &str) -> VoiceApp {
    VoiceApp::new(&crate::config::BarConfig::from_text(text).unwrap().voice)
}

#[test]
fn everything_is_refused_while_the_table_is_absent() {
    let off = app("");
    for v in ReadVerb::ALL {
        assert_eq!(off.answer(&Request::Read(v)), Reply::Error("read aloud is off: [voice] tts is not set".into()), "{v:?}");
    }
    assert_eq!(off.answer(&Request::Dictate(DictateVerb::Toggle)), Reply::Error("dictation is off: [voice] stt is not set".into()));
}

#[test]
fn a_configured_half_answers_done_for_now() {
    let on = app("[voice]\ntts = [\"t\", \"{out}\"]\nstt = [\"s\", \"{file}\"]\n");
    assert_eq!(on.answer(&Request::Read(ReadVerb::Selection)), Reply::Done);
    assert_eq!(on.answer(&Request::Read(ReadVerb::Stop)), Reply::Error("nothing is being read".into()));
    assert_eq!(on.answer(&Request::Dictate(DictateVerb::Cancel)), Reply::Done);
}

#[test]
fn voice_read_text_wipes_and_notes_nothing() {
    let mut v = app("[voice]\ntts = [\"t\", \"{out}\"]\n");
    for blank in ["", "  \n\t "] {
        assert!(v.sentences_of(blank.into(), None).is_empty(), "{blank:?}");
        assert_eq!(v.note(), Some(Note::NothingToRead));
        v.note = None;
    }
    assert_eq!(v.sentences_of("Hello there.".into(), None), ["Hello there."]);
    assert_eq!(v.note(), None, "a text to read leaves no note");
}

#[test]
fn a_request_that_is_not_voice_s_is_an_error() {
    assert_eq!(app("").answer(&Request::Toggle), Reply::Error("not a voice request".into()));
}
