use super::*;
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
