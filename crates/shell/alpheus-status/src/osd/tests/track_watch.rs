//! Tests of the track's trigger memory.

use crate::osd::passive::track_watch::TrackWatch;
use crate::osd::tests::support::millis;
use crate::osd::tests::support::settled_track;
use crate::osd::tests::support::track;
use crate::osd::watch::GRACE;
use std::time::Duration;
use std::time::Instant;

#[test]
fn track_first_view_is_the_baseline() {
    let t0 = Instant::now();
    let mut w = TrackWatch::default();
    assert_eq!(w.hear(Some(&track(true, "A")), t0), None, "playing, but the first view");
    let mut paused = TrackWatch::default();
    assert_eq!(paused.hear(Some(&track(false, "A")), t0), None);
}

#[test]
fn track_a_new_title_while_playing_shows() {
    let (mut w, late) = settled_track();
    assert_eq!(w.hear(Some(&track(true, "B")), late), Some("B".to_string()));
    assert_eq!(w.hear(Some(&track(true, "B")), late + millis(10)), None, "the same title again");
    assert_eq!(w.hear(Some(&track(true, "C")), late + millis(20)), Some("C".to_string()));
}

#[test]
fn track_a_new_title_while_paused_shows_nothing_and_resume_shows_nothing() {
    let (mut w, late) = settled_track();
    assert_eq!(w.hear(Some(&track(false, "A")), late), None, "paused");
    assert_eq!(w.hear(Some(&track(false, "B")), late + millis(10)), None, "skipped while paused");
    assert_eq!(w.hear(Some(&track(true, "B")), late + millis(20)), None, "the title was learnt while paused");
}

#[test]
fn track_pause_and_resume_of_the_same_title_show_nothing() {
    let (mut w, late) = settled_track();
    assert_eq!(w.hear(Some(&track(false, "A")), late), None);
    assert_eq!(w.hear(Some(&track(true, "A")), late + millis(10)), None);
    assert_eq!(w.hear(Some(&track(false, "A")), late + millis(20)), None);
}

#[test]
fn track_titles_inside_the_grace_after_a_player_appears_show_nothing() {
    let (mut w, late) = settled_track();
    assert_eq!(w.hear(None, late), None, "the last player left");
    let back = late + millis(100);
    assert_eq!(w.hear(Some(&track(true, "Loading")), back), None, "a player appears: the baseline");
    assert_eq!(w.hear(Some(&track(true, "B")), (back + GRACE).checked_sub(millis(1)).unwrap()), None, "its metadata settling");
    assert_eq!(w.hear(Some(&track(true, "C")), back + GRACE), Some("C".to_string()), "at the grace end it is over");
}

#[test]
fn track_the_player_leaving_takes_a_new_baseline() {
    let (mut w, late) = settled_track();
    assert_eq!(w.hear(None, late), None);
    assert_eq!(w.hear(Some(&track(true, "B")), late + Duration::from_secs(5)), None, "however late: a baseline");
    let later = late + Duration::from_secs(10);
    assert_eq!(w.hear(Some(&track(true, "C")), later), Some("C".to_string()));
}
