use super::*;

const MAX: Duration = Duration::from_secs(60);
const ENDS: Ends = Ends { can_type: true, can_copy: true };

fn model() -> Dictation {
    Dictation::new(MAX)
}

/// A dictation whose recorder was stopped and ended with a file, in `Transcribing`.
fn transcribing() -> Dictation {
    let mut d = model();
    d.key();
    d.key();
    assert_eq!(d.recorder_ended(true), [DAct::Transcribe]);
    d
}

fn has_remove(acts: &[DAct]) -> bool {
    acts.contains(&DAct::RemoveFiles)
}

#[test]
fn the_key_toggles() {
    let mut d = model();
    assert_eq!(d.key(), [DAct::Record, DAct::ArmCap(MAX)]);
    assert_eq!(d.key(), [DAct::Interrupt, DAct::ArmStop(STOP_LIMIT)]);
    assert_eq!(d.phase(), Phase::Stopping);
    assert!(d.key().is_empty(), "a third press while stopping does nothing");
}

#[test]
fn the_cap_stops_like_the_key() {
    let mut d = model();
    assert!(d.cap_reached().is_empty(), "no recording: nothing to stop");
    d.key();
    assert_eq!(d.cap_reached(), [DAct::Interrupt, DAct::ArmStop(STOP_LIMIT)]);
    assert!(d.cap_reached().is_empty(), "stopping already");
}

#[test]
fn cancel_throws_the_recording_away() {
    let mut d = model();
    assert!(d.cancel().is_empty());
    d.key();
    assert_eq!(d.cancel(), [DAct::EndRecorder, DAct::RemoveFiles, DAct::Clear]);
    assert_eq!(d.phase(), Phase::Idle);
    d.key();
    d.key();
    assert_eq!(d.cancel(), [DAct::EndRecorder, DAct::RemoveFiles, DAct::Clear], "stopping too");
    let mut t = transcribing();
    assert_eq!(t.cancel(), [DAct::EndRecogniser, DAct::RemoveFiles, DAct::Clear]);
    assert_eq!(t.phase(), Phase::Idle);
}

#[test]
fn cancel_leaves_a_typing_alone() {
    let mut d = transcribing();
    d.recogniser_ended(Some(0), Some("a".into()), &ENDS);
    assert_eq!(d.phase(), Phase::Typing);
    assert!(d.cancel().is_empty(), "the text is already on its way");
}

#[test]
fn a_recorder_that_dies_alone_fails() {
    let mut d = model();
    d.key();
    assert_eq!(d.recorder_ended(true), [DAct::RemoveFiles, DAct::Failed], "not asked to stop: a failure");
    assert_eq!(d.phase(), Phase::Idle);
    d.key();
    d.key();
    assert_eq!(d.recorder_ended(false), [DAct::RemoveFiles, DAct::Failed], "no file");
}

#[test]
fn line_breaks_are_flattened() {
    assert_eq!(flatten(" bonjour\nle\t monde \n"), "bonjour le monde");
    let mut d = transcribing();
    assert_eq!(
        d.recogniser_ended(Some(0), Some(" bonjour\nle\t monde \n".into()), &ENDS),
        [DAct::RemoveFiles, DAct::Type("bonjour le monde".into())]
    );
}

#[test]
fn control_characters_never_reach_the_typer() {
    assert_eq!(flatten("a\x1b[31mb\x7f c\u{9b}d\0\r\ne"), "a[31mb cd e");
    assert_eq!(flatten("\x1b \x07"), "", "only controls: nothing heard");
    assert_eq!(flatten("caf\u{e9} \u{4e2d}\u{6587}"), "caf\u{e9} \u{4e2d}\u{6587}", "text is kept");
}

#[test]
fn nothing_heard() {
    let mut d = transcribing();
    assert_eq!(d.recogniser_ended(Some(0), Some(" \n\t".into()), &ENDS), [DAct::RemoveFiles, DAct::Note(Note::NothingHeard)]);
    assert_eq!(d.phase(), Phase::Idle);
}

#[test]
fn a_recogniser_that_fails_fails() {
    for (code, text) in [(Some(1), Some("x".to_string())), (None, Some("x".to_string())), (Some(0), None)] {
        let mut d = transcribing();
        assert_eq!(d.recogniser_ended(code, text, &ENDS), [DAct::RemoveFiles, DAct::Failed]);
        assert_eq!(d.phase(), Phase::Idle);
    }
}

#[test]
fn typed_text_clears_the_pill() {
    let mut d = transcribing();
    d.recogniser_ended(Some(0), Some("a".into()), &ENDS);
    assert_eq!(d.typer_ended(true, "a".into(), &ENDS), [DAct::Clear]);
    assert_eq!(d.phase(), Phase::Idle);
}

#[test]
fn the_copy_fallback_covers_every_way_typing_fails() {
    // The typer failed (or could not start).
    let mut d = transcribing();
    let mut path = d.recogniser_ended(Some(0), Some("bonjour".into()), &ENDS);
    let acts = d.typer_ended(false, "bonjour".into(), &ENDS);
    assert_eq!(acts, [DAct::RemoveFiles, DAct::Copy(Copy::Bytes("bonjour".into()))]);
    path.extend(acts);
    assert!(has_remove(&path));
    // No typer configured.
    let mut d = transcribing();
    let no_type = Ends { can_type: false, ..ENDS };
    assert_eq!(
        d.recogniser_ended(Some(0), Some("bonjour".into()), &no_type),
        [DAct::RemoveFiles, DAct::Copy(Copy::Bytes("bonjour".into()))]
    );
    // Over a page: through the file.
    let mut d = transcribing();
    let long = "mot ".repeat(1250);
    let flat = flatten(&long);
    assert!(flat.len() > MAX_INPUT);
    assert_eq!(d.recogniser_ended(Some(0), Some(long), &ENDS), [DAct::RemoveFiles, DAct::Copy(Copy::File(flat))]);
    // Exactly one page still goes by the pipe, and typed.
    let mut d = transcribing();
    let page = "a".repeat(MAX_INPUT);
    assert_eq!(d.recogniser_ended(Some(0), Some(page.clone()), &ENDS), [DAct::RemoveFiles, DAct::Type(page)]);
    // Nothing to copy with: dropped, said so.
    let no_copy = Ends { can_copy: false, ..ENDS };
    let mut d = transcribing();
    d.recogniser_ended(Some(0), Some("bonjour".into()), &ENDS);
    assert_eq!(d.typer_ended(false, "bonjour".into(), &no_copy), [DAct::RemoveFiles, DAct::Note(Note::NothingToCopyWith)]);
    assert_eq!(d.phase(), Phase::Idle);
    let both = Ends { can_type: false, can_copy: false };
    let mut d = transcribing();
    assert_eq!(d.recogniser_ended(Some(0), Some("bonjour".into()), &both), [DAct::RemoveFiles, DAct::Note(Note::NothingToCopyWith)]);
    // The copy itself.
    let mut d = transcribing();
    d.recogniser_ended(Some(0), Some("a".into()), &no_type_copy());
    assert_eq!(d.copy_ended(true), [DAct::RemoveFiles, DAct::Note(Note::CopiedPasteIt)]);
    let mut d = transcribing();
    d.recogniser_ended(Some(0), Some("a".into()), &no_type_copy());
    assert_eq!(d.copy_ended(false), [DAct::RemoveFiles, DAct::Failed]);
    assert_eq!(d.phase(), Phase::Idle);
}

fn no_type_copy() -> Ends {
    Ends { can_type: false, can_copy: true }
}

#[test]
fn a_stale_end_changes_nothing() {
    let mut d = model();
    assert!(d.recorder_ended(true).is_empty());
    assert!(d.recogniser_ended(Some(0), Some("a".into()), &ENDS).is_empty());
    assert!(d.typer_ended(true, "a".into(), &ENDS).is_empty());
    assert!(d.copy_ended(true).is_empty());
    assert_eq!(d.phase(), Phase::Idle);
}

#[test]
fn the_view_follows_the_phase() {
    let mut d = model();
    assert_eq!(d.view(), None);
    d.key();
    assert_eq!(d.view(), Some(DictView::Recording));
    d.key();
    assert_eq!(d.view(), Some(DictView::Recording));
    d.recorder_ended(true);
    assert_eq!(d.view(), Some(DictView::Transcribing));
    assert!(d.running());
}

#[test]
fn a_recorder_that_does_not_stop_is_ended_and_what_it_wrote_is_read() {
    assert_eq!(STOP_LIMIT, Duration::from_secs(2));
    let mut d = model();
    d.key();
    assert!(d.stop_limit_reached(true).is_empty(), "still recording: nothing to end");
    d.key();
    assert_eq!(d.stop_limit_reached(true), [DAct::EndRecorder, DAct::Transcribe]);
    assert_eq!(d.phase(), Phase::Transcribing);
    assert!(d.stop_limit_reached(true).is_empty(), "no longer stopping");
    let mut d = model();
    d.key();
    d.key();
    let acts = d.stop_limit_reached(false);
    assert_eq!(acts[0], DAct::EndRecorder);
    assert!(has_remove(&acts) && acts.contains(&DAct::Failed), "an empty recording fails");
    assert_eq!(d.phase(), Phase::Idle);
    assert!(Dictation::new(MAX).stop_limit_reached(true).is_empty());
}

#[test]
fn max_seconds_applies_at_the_next_recording() {
    let mut d = model();
    assert_eq!(d.key()[1], DAct::ArmCap(MAX), "this recording armed the old cap");
    d.set_max(Duration::from_secs(120));
    assert_eq!(d.cap_reached(), [DAct::Interrupt, DAct::ArmStop(STOP_LIMIT)], "the cap in progress is the one already armed");
    d.recorder_ended(false);
    assert_eq!(d.key()[1], DAct::ArmCap(Duration::from_secs(120)), "the next recording takes the new limit");
}
