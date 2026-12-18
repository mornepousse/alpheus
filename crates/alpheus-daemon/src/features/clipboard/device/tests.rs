//! The tests of the data-control device's owner.

use super::*;

#[test]
fn a_finished_device_is_remade_once_until_a_seat_event() {
    let mut refinished = false;
    assert!(refinish(&mut refinished), "the first finish re-attaches");
    assert!(!refinish(&mut refinished), "a second one with no seat event in between does not");
    refinished = false; // what `follow` does
    assert!(refinish(&mut refinished));
}

#[test]
fn the_deadline_exists_only_while_reading() {
    let t = Instant::now();
    assert_eq!(read_deadline(None), None);
    assert_eq!(read_deadline(Some(t)), Some(t + READ_DEADLINE));
}

struct Counting(std::rc::Rc<std::cell::Cell<u32>>);

impl Destroy for Counting {
    fn destroy(&self) {
        self.0.set(self.0.get() + 1);
    }
}

#[test]
fn the_primary_offer_goes_at_once_unless_voice_asks() {
    let now = Instant::now();
    let count = std::rc::Rc::new(std::cell::Cell::new(0));
    let mut slot = None;
    hold(&mut slot, Some(Counting(count.clone())), false, now);
    assert_eq!((count.get(), slot.is_none()), (1, true), "nobody asked: destroyed at once");
    hold(&mut slot, Some(Counting(count.clone())), true, now);
    assert_eq!((count.get(), slot.is_some()), (1, true), "voice asked: kept");
    hold(&mut slot, Some(Counting(count.clone())), true, now);
    assert_eq!(count.get(), 2, "the next one destroys it");
    hold(&mut slot, None, true, now);
    assert_eq!((count.get(), slot.is_none()), (3, true), "no selection clears and destroys");
}

#[test]
fn the_deadline_covers_both_reads() {
    let t = Instant::now();
    let later = t + std::time::Duration::from_millis(300);
    assert_eq!(deadline_for(None, None), None);
    assert_eq!(deadline_for(Some(later), Some(t)), Some(t + READ_DEADLINE));
    assert_eq!(deadline_for(Some(t), Some(later)), Some(t + READ_DEADLINE));
    assert_eq!(deadline_for(None, Some(later)), Some(later + READ_DEADLINE));
    assert_eq!(deadline_for(Some(t), None), Some(t + READ_DEADLINE));
}

#[test]
fn history_off_reads_nothing() {
    let verdict = Verdict::Read("text/plain");
    let voice_only = Wants { history: false, voice: true };
    assert_eq!(plan(voice_only, verdict), Plan { hold: true, read: None }, "held, never read");
    assert_eq!(plan(Wants { history: true, voice: true }, verdict), Plan { hold: true, read: Some("text/plain") });
    assert_eq!(plan(Wants { history: true, voice: false }, verdict), Plan { hold: false, read: Some("text/plain") });
    assert_eq!(plan(Wants { history: true, voice: true }, Verdict::Skip(Skip::Sensitive)).read, None);
}

#[test]
fn an_offer_that_arrives_in_the_password_quiet_window_is_never_held() {
    let voice = Wants { history: false, voice: true };
    assert_eq!(plan(voice, Verdict::Skip(Skip::Quiet)), Plan { hold: false, read: None });
    assert!(plan(voice, Verdict::Read("text/plain")).hold);
    assert!(holds(true, false));
    assert!(!holds(true, true), "the primary offer too");
    assert!(!holds(false, false));
}

#[test]
fn the_device_is_wanted_by_either_and_the_history_by_its_own() {
    assert!(!Wants { history: false, voice: false }.any());
    assert!(Wants { history: true, voice: false }.any());
    assert!(Wants { history: false, voice: true }.any());
    assert!(history_for(Wants { history: false, voice: true }).is_none(), "voice alone keeps no history");
    assert!(history_for(Wants { history: true, voice: false }).is_some());
}

#[test]
fn a_voice_timeout_never_drops_a_history_read_in_progress() {
    let t = Instant::now();
    let now = t + READ_DEADLINE + std::time::Duration::from_millis(1);
    let fresh = Some(now - std::time::Duration::from_millis(10));
    assert!(!drops_history_read(fresh, || true, now), "voice ran out, the history's read is young");
    assert!(drops_history_read(Some(t), || true, now), "its own deadline passed");
    assert!(drops_history_read(fresh, || false, now), "neither is voice's: the history's goes");
    assert!(!drops_history_read(None, || true, now));
}

#[test]
fn history_only_users_get_no_primary_events() {
    assert_eq!(control::wlr_version(false), 1);
    assert_eq!(control::wlr_version(true), 2);
}

#[test]
fn clipboard_off_drops_clipboard_app_and_its_history() {
    let off = Wants { history: false, voice: false };
    assert_eq!(clipboard_move(Some(true), off), ClipMove::Drop, "the device, the manager and the history go");
    assert_eq!(clipboard_move(Some(false), off), ClipMove::Drop, "a device kept for voice goes too, once voice no longer asks");
    // Voice still reads selections: the device stays, the history alone goes.
    assert_eq!(clipboard_move(Some(true), Wants { history: false, voice: true }), ClipMove::History);
    assert_eq!(clipboard_move(None, off), ClipMove::Keep, "nothing bound, nothing to free");
    assert_eq!(clipboard_move(Some(true), Wants { history: true, voice: false }), ClipMove::Keep);
}

#[test]
fn clipboard_on_binds_the_clipboard_protocol_with_an_empty_history() {
    let on = Wants { history: true, voice: false };
    assert_eq!(clipboard_move(None, on), ClipMove::Bind);
    assert_eq!(clipboard_move(Some(false), on), ClipMove::History, "the device was there for voice: the history starts empty");
    assert!(history_for(on).unwrap().rows().is_empty(), "no entry carried over from before");
}
