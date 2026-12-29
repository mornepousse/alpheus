//! Tests of an end's notification (`end.rs`).

use super::support::L;
use crate::focus::end::{End, incoming};
use crate::focus::phase::Phase;
use alpheus_vocab::notify::incoming::Incoming;
use alpheus_vocab::notify::urgency::Urgency;

#[test]
fn the_notifications_say_what_ended() {
    let n = |e| incoming(e, &L);
    let same = |i: &Incoming| {
        assert_eq!((i.urgency, i.tag.as_deref(), i.app_name.as_str()), (Urgency::Normal, Some("timer"), "alpheus"));
        assert_eq!((i.expire_ms, i.replaces_id, i.category.as_deref()), (-1, 0, None));
        assert!(i.actions.is_empty() && !i.transient && !i.resident);
    };
    let c = n(End::Countdown { total: 1_500_000 }).unwrap();
    assert_eq!((c.summary.as_str(), c.body.as_str()), ("Timer done", "25 min"));
    same(&c);
    let w = n(End::WorkDone { next: Phase::ShortBreak }).unwrap();
    assert_eq!((w.summary.as_str(), w.body.as_str()), ("Break time", "Short break \u{b7} 5 min"));
    same(&w);
    let w = n(End::WorkDone { next: Phase::LongBreak }).unwrap();
    assert_eq!(w.body, "Long break \u{b7} 15 min");
    let b = n(End::BreakDone { round: 2 }).unwrap();
    assert_eq!((b.summary.as_str(), b.body.as_str()), ("Back to work", "Round 2 of 4 \u{b7} 25 min"));
    same(&b);
    let s = n(End::SetDone { rounds: 4 }).unwrap();
    assert_eq!((s.summary.as_str(), s.body.as_str()), ("Pomodoro done", "4 rounds"));
    same(&s);
    assert_eq!(n(End::SetDone { rounds: 1 }).unwrap().body, "1 round");
    assert_eq!(n(End::StopwatchCap), None);
}
