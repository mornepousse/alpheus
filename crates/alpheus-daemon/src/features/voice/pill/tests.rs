use super::*;
use crate::features::voice::Speed;

fn view(at: usize, waiting: bool, speed: Option<Speed>) -> PillView {
    PillView::Reading(ReadView { at, of: 12, waiting, paused: false, speed })
}

const ALL: [Button; 5] = [Button::PauseResume, Button::Slower, Button::Faster, Button::Next, Button::Stop];

#[test]
fn reading_shows_progress_and_speed() {
    let (line, buttons) = rows(&view(3, false, Some(Speed(150))));
    assert!(line.contains("3/12") && line.contains("×1.5"), "{line}");
    assert!(!line.contains('…'));
    assert_eq!(buttons, ALL);
}

#[test]
fn waiting_shows_an_ellipsis() {
    for at in [1, 3] {
        let (line, _) = rows(&view(at, true, None));
        assert!(line.contains(&format!("{at}/12")) && line.contains('…'), "{line}");
    }
}

#[test]
fn no_speed_no_speed_buttons() {
    let (line, buttons) = rows(&view(2, false, None));
    assert!(!line.contains('×'), "{line}");
    assert_eq!(buttons, [Button::PauseResume, Button::Next, Button::Stop]);
}

#[test]
fn a_pause_is_told() {
    let paused = PillView::Reading(ReadView { at: 2, of: 5, waiting: false, paused: true, speed: None });
    assert_ne!(rows(&paused).0, rows(&view(2, false, None)).0);
}

#[test]
fn dictation_has_one_stop_button() {
    assert_eq!(rows(&PillView::Recording), ("● recording".to_string(), vec![Button::Stop]));
    assert_eq!(rows(&PillView::Transcribing), ("transcribing…".to_string(), vec![Button::Stop]));
}

#[test]
fn notes_say_their_words() {
    for note in [Note::NothingToRead, Note::NothingHeard, Note::CopiedPasteIt, Note::NothingToCopyWith] {
        assert_eq!(rows(&PillView::Note(note)), (note.text().to_string(), Vec::new()));
    }
}

#[test]
fn hit_maps_cells_to_buttons() {
    // One cell per glyph, one between: buttons at 10, 12, 14, 16, 18.
    for (i, button) in ALL.into_iter().enumerate() {
        assert_eq!(hit(&ALL, 10 + 2 * i, 10), Some(button));
    }
    assert_eq!(hit(&ALL, 11, 10), None, "the gap");
    assert_eq!(hit(&ALL, 9, 10), None, "before the first");
    assert_eq!(hit(&ALL, 20, 10), None, "past the last");
    assert_eq!(hit(&[Button::Stop], 10, 10), Some(Button::Stop));
}

#[test]
fn the_margin_clears_the_osd() {
    assert_eq!(margin(12, 40), 60);
}
