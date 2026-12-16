use super::*;
use crate::features::voice::reader::ReadView;
use crate::features::voice::{Note, Speed};

fn reading(speed: Option<Speed>) -> PillView {
    PillView::Reading(ReadView { at: 3, of: 12, waiting: false, paused: false, speed })
}

#[test]
fn the_buttons_sit_where_the_hit_test_looks() {
    for view in [reading(Some(Speed(150))), reading(None), PillView::Recording, PillView::Transcribing] {
        let l = layout(&view);
        let row = &l.boxed.rows[0];
        for (i, b) in l.buttons.iter().enumerate() {
            let cell = l.first_button + 2 * i;
            assert_eq!(row.cells()[cell].ch, b.glyph(), "{view:?} button {i}");
            assert_eq!(pill::hit(&l.buttons, cell, l.first_button), Some(*b));
        }
    }
}

#[test]
fn a_note_is_a_row_without_buttons() {
    let l = layout(&PillView::Note(Note::NothingToRead));
    assert!(l.buttons.is_empty());
    let text: String = l.boxed.rows[0].cells().iter().map(|c| c.ch).collect();
    assert!(text.contains("nothing to read"), "{text}");
}

#[test]
fn an_unchanged_view_is_an_unchanged_row() {
    // The same view gives the same row: an unchanged pill is not repainted.
    assert_eq!(layout(&reading(None)).boxed, layout(&reading(None)).boxed);
    assert_ne!(layout(&reading(None)).boxed, layout(&reading(Some(Speed(100)))).boxed);
}
