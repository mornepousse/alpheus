use super::*;
use crate::clipboard::offer::Skip;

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
