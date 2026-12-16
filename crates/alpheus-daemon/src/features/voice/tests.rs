use super::*;

#[test]
fn a_grown_sentence_is_cut_again() {
    let sentence = format!("{} git {}", "mot".repeat(30), "fin".repeat(20));
    let lexicon = Lexicon::parse(&format!("git = {}\n", "grandmot ".repeat(500)));
    let pieces = prepare(&sentence, Some(&lexicon));
    assert!(pieces.len() > 1);
    let page = alpheus_common::exec::MAX_INPUT;
    assert!(pieces.iter().all(|p| p.len() < page), "{:?}", pieces.iter().map(String::len).collect::<Vec<_>>());
}

/// A sentence the lexicon grows to exactly one page (the engine's newline would be the byte past it).
#[test]
fn a_sentence_grown_to_exactly_one_page_is_cut() {
    let replacement = format!("{}ww", "w ".repeat(2045));
    let lexicon = Lexicon::parse(&format!("git = {replacement}\n"));
    assert_eq!("a git b".len() - 3 + replacement.len(), alpheus_common::exec::MAX_INPUT);
    let pieces = prepare("a git b", Some(&lexicon));
    assert!(pieces.len() > 1, "{}", pieces.len());
    assert!(pieces.iter().all(|p| p.len() < alpheus_common::exec::MAX_INPUT));
}

#[test]
fn without_a_lexicon_prepare_is_splitting() {
    assert_eq!(prepare("Une phrase assez longue pour rester seule.", None), ["Une phrase assez longue pour rester seule."]);
}

fn state() -> State {
    State { reads: true, dictates: true, reading: false, dictating: false, speed_at: SpeedAt::Engine }
}

/// Every refusal, in its exact words, and the accepted rows beside them.
#[test]
fn verbs_refuse_with_fixed_text() {
    let r = Verb::Read;
    let d = Verb::Dictate;
    let reading = State { reading: true, ..state() };
    let dictating = State { dictating: true, ..state() };
    let rows: Vec<(Verb, State, Result<(), &str>)> = vec![
        (r(ReadVerb::Selection), State { reads: false, ..state() }, Err("read aloud is off: [voice] tts is not set")),
        (r(ReadVerb::Stop), State { reads: false, reading: true, ..state() }, Err("read aloud is off: [voice] tts is not set")),
        (r(ReadVerb::Selection), dictating, Err("dictation is running")),
        (r(ReadVerb::Area), dictating, Err("dictation is running")),
        (r(ReadVerb::Sample), dictating, Err("dictation is running")),
        (r(ReadVerb::Sample), State { reads: false, ..state() }, Err("read aloud is off: [voice] tts is not set")),
        (r(ReadVerb::Pause), state(), Err("nothing is being read")),
        (r(ReadVerb::Faster), state(), Err("nothing is being read")),
        (r(ReadVerb::Stop), state(), Err("nothing is being read")),
        (
            r(ReadVerb::Faster),
            State { speed_at: SpeedAt::Nowhere, ..reading },
            Err("the reading speed is fixed: no {speed} in [voice] tts or player"),
        ),
        (
            r(ReadVerb::Slower),
            State { speed_at: SpeedAt::Nowhere, ..reading },
            Err("the reading speed is fixed: no {speed} in [voice] tts or player"),
        ),
        (d(DictateVerb::Toggle), State { dictates: false, ..state() }, Err("dictation is off: [voice] stt is not set")),
        (d(DictateVerb::Cancel), State { dictates: false, ..state() }, Err("dictation is off: [voice] stt is not set")),
        (r(ReadVerb::Selection), state(), Ok(())),
        (r(ReadVerb::Selection), reading, Ok(())),
        (r(ReadVerb::Area), reading, Ok(())),
        (r(ReadVerb::Sample), state(), Ok(())),
        (r(ReadVerb::Sample), reading, Ok(())),
        (r(ReadVerb::Pause), reading, Ok(())),
        (r(ReadVerb::Next), reading, Ok(())),
        (r(ReadVerb::Faster), reading, Ok(())),
        (r(ReadVerb::Faster), State { speed_at: SpeedAt::Player, ..reading }, Ok(())),
        (d(DictateVerb::Toggle), state(), Ok(())),
        (d(DictateVerb::Toggle), dictating, Ok(())),
        (d(DictateVerb::Cancel), state(), Ok(())),
        (d(DictateVerb::Cancel), dictating, Ok(())),
    ];
    for (verb, s, want) in rows {
        assert_eq!(verdict(verb, &s), want, "{verb:?} in {s:?}");
    }
}

#[test]
fn the_pill_notes_have_their_words_and_durations() {
    use std::time::Duration;
    let notes = [
        (Note::NothingToRead, "nothing to read", 2),
        (Note::NothingHeard, "nothing heard", 2),
        (Note::CopiedPasteIt, "copied, paste it", 3),
        (Note::NothingToCopyWith, "nothing to copy with", 3),
    ];
    for (n, text, secs) in notes {
        assert_eq!((n.text(), n.lasts()), (text, Duration::from_secs(secs)));
    }
}

#[test]
fn the_read_key_replaces_or_stops() {
    let t = Instant::now();
    let later = t + Duration::from_secs(1);
    assert_eq!(on_read_key(None, None), KeyAct::Start);
    assert_eq!(on_read_key(None, Some(later)), KeyAct::Start);
    assert_eq!(on_read_key(Some(t), Some(later)), KeyAct::Replace, "a newer selection");
    assert_eq!(on_read_key(Some(t), Some(t)), KeyAct::Stop, "the same one");
    assert_eq!(on_read_key(Some(later), Some(t)), KeyAct::Stop, "an older one");
    assert_eq!(on_read_key(Some(t), None), KeyAct::Stop);
}
