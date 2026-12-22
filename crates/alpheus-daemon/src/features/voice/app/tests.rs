use super::*;
use crate::features::voice::Note;
use alpheus_common::launcher_ipc::{DictateVerb, ReadVerb};

fn app(text: &str) -> VoiceApp {
    // The state folder is one that does not exist: a test never reads the owner's.
    let config = alpheus_config::config::BarConfig::from_text(text).unwrap().voice;
    VoiceApp::in_dirs(&config, alpheus_common::paths::runtime_dir().join("alpheus"), std::env::temp_dir().join("alpheus-voice-no-state"))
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

#[test]
fn dropping_the_feature_ends_every_child() {
    use alpheus_common::exec::fake::FakeExecutor;
    use std::os::unix::fs::DirBuilderExt;
    let dir = std::env::temp_dir().join(format!("alpheus-voice-drop-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let config = alpheus_config::config::BarConfig::from_text("[voice]\nstt = [\"s\", \"{file}\"]\n").unwrap().voice;
    let exec = FakeExecutor::new();
    exec.watch_ok("pw-record", None);
    let mut v = VoiceApp::in_dirs(&config, dir.clone(), dir.join("state"));
    v.dictate(&exec, &Vec::new, DictateVerb::Toggle);
    assert!(dir.join("dictation.wav").exists());
    let child = exec.children().remove(0);
    assert!(!child.killed());
    drop(v);
    assert!(child.killed(), "the recorder is killed and reaped");
    assert!(!dir.join("dictation.wav").exists(), "the file is removed");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_dictation_reads_as_running_to_the_verbs() {
    use alpheus_common::exec::fake::FakeExecutor;
    let config =
        alpheus_config::config::BarConfig::from_text("[voice]\ntts = [\"t\", \"{out}\"]\nstt = [\"s\", \"{file}\"]\n").unwrap().voice;
    let dir = std::env::temp_dir().join(format!("alpheus-voice-run-{}", std::process::id()));
    let exec = FakeExecutor::new();
    exec.watch_ok("pw-record", None);
    let mut v = VoiceApp::in_dirs(&config, dir.clone(), dir.join("state"));
    assert_eq!(v.answer(&Request::Read(ReadVerb::Selection)), Reply::Done);
    v.dictate(&exec, &Vec::new, DictateVerb::Toggle);
    assert_eq!(v.answer(&Request::Read(ReadVerb::Selection)), Reply::Error("dictation is running".into()));
    drop(v);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_one_timer_follows_the_stop_limit() {
    use alpheus_common::exec::fake::FakeExecutor;
    let config = alpheus_config::config::BarConfig::from_text("[voice]\nstt = [\"s\", \"{file}\"]\n").unwrap().voice;
    let dir = std::env::temp_dir().join(format!("alpheus-voice-stop-{}", std::process::id()));
    let exec = FakeExecutor::new();
    exec.watch_ok("pw-record", None);
    let mut v = VoiceApp::in_dirs(&config, dir.clone(), dir.join("state"));
    v.dictate(&exec, &Vec::new, DictateVerb::Toggle);
    let cap = v.deadline().expect("the cap");
    v.dictate(&exec, &Vec::new, DictateVerb::Toggle);
    let stop = v.deadline().expect("the stop limit");
    assert!(stop < cap, "two seconds, not the cap");
    drop(v);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_panicking_verb_is_answered_not_propagated() {
    assert_eq!(guard(|| Reply::Done), Reply::Done);
    assert_eq!(guard(|| panic!("a text")), Reply::Error("voice failed".into()));
}

#[test]
fn a_panicking_child_callback_removes_its_watch() {
    assert_eq!(child_guard(|| PostAction::Continue), PostAction::Continue);
    assert_eq!(child_guard(|| panic!("a text")), PostAction::Remove);
}

#[test]
fn a_panicking_timer_callback_is_survived() {
    assert!(timer_guard(|| {}), "a step that ran");
    assert!(!timer_guard(|| panic!("a text")), "a step that panicked");
}

#[test]
fn a_skipped_lexicon_is_logged_once() {
    let mut v = app("[voice]\ntts = [\"t\", \"{out}\"]\nlexicon = \"/nonexistent/lexicon\"\n");
    assert!(v.lexicon().is_none());
    assert!(!v.lexicon_skip_to_log(), "the first skip already logged");
    assert!(v.lexicon().is_none());
    assert!(!v.lexicon_skip_to_log());
}

#[test]
fn an_area_is_stamped_with_the_key_press() {
    let mut v = app("[voice]\ntts = [\"t\", \"{out}\"]\n");
    let pressed = Instant::now() - std::time::Duration::from_secs(5);
    v.area_pressed = Some(pressed);
    assert_eq!(v.area_stamp(), pressed);
    assert!(v.area_stamp() > pressed, "taken once; then now");
}

#[test]
fn the_pill_exists_only_with_a_view() {
    let mut v = app("[voice]\ntts = [\"t\", \"{out}\"]\n");
    assert_eq!(v.view(), None, "nothing to show at rest");
    assert_eq!(v.deadline(), None, "and nothing armed");
    let before = Instant::now();
    v.settle_note(&Out { note: Some(Note::CopiedPasteIt), ..Out::default() });
    assert_eq!(v.view(), Some(PillView::Note(Note::CopiedPasteIt)));
    let until = v.deadline().expect("the timer is armed to the note's end");
    assert!(until >= before + Note::CopiedPasteIt.lasts() && until <= Instant::now() + Note::CopiedPasteIt.lasts());
    v.expire_note(until - std::time::Duration::from_millis(1));
    assert!(v.view().is_some(), "not before its time");
    v.expire_note(until);
    assert_eq!(v.view(), None, "its expiry takes the pill away");
    assert_eq!(v.deadline(), None);
}

#[test]
fn a_pill_click_is_its_verb() {
    use super::super::pill::{Button, verb_of};
    use crate::features::voice::reader::ReadView;
    let reading = PillView::Reading(ReadView { at: 2, of: 5, waiting: false, paused: false, speed: None });
    for (button, verb) in [
        (Button::PauseResume, ReadVerb::Pause),
        (Button::Slower, ReadVerb::Slower),
        (Button::Faster, ReadVerb::Faster),
        (Button::Next, ReadVerb::Next),
        (Button::Stop, ReadVerb::Stop),
    ] {
        assert_eq!(verb_of(&reading, button), Some(Request::Read(verb)), "{button:?}");
    }
    assert_eq!(verb_of(&PillView::Recording, Button::Stop), Some(Request::Dictate(DictateVerb::Toggle)));
    assert_eq!(verb_of(&PillView::Transcribing, Button::Stop), Some(Request::Dictate(DictateVerb::Cancel)));
    assert_eq!(verb_of(&PillView::Recording, Button::Next), None, "a button the pill does not draw");
    assert_eq!(verb_of(&PillView::Note(Note::NothingHeard), Button::Stop), None, "a note has no button");
}

#[test]
fn a_refused_pill_is_logged_once_per_view() {
    let mut v = app("[voice]\ntts = [\"t\", \"{out}\"]\n");
    assert!(v.refusal_to_log(), "the first refusal is logged");
    assert!(!v.refusal_to_log(), "not again at the next sync");
    v.refusal_forgotten();
    assert!(v.refusal_to_log(), "a later view is logged afresh");
}

#[test]
fn nothing_to_read_goes_away_after_its_time() {
    let mut v = app("[voice]\ntts = [\"t\", \"{out}\"]\n");
    let before = Instant::now();
    assert!(v.prepared(" \n\t ".to_string()).is_empty());
    assert_eq!(v.view(), Some(PillView::Note(Note::NothingToRead)));
    let until = v.deadline().expect("the timer is armed to the note's end");
    assert!(until >= before + Note::NothingToRead.lasts() && until <= Instant::now() + Note::NothingToRead.lasts());
    v.expire_note(until);
    assert_eq!(v.view(), None, "the note goes at its end");
}

#[test]
fn a_shown_note_always_has_an_end() {
    let mut v = app("[voice]\ntts = [\"t\", \"{out}\"]\n");
    v.show_note(Note::NothingToRead);
    assert!(v.deadline().is_some(), "a note without an end would stay on screen for good");
}
