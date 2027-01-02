//! A countdown's name: how long it lasts, and what its end says.

use super::support::{L, T0};
use crate::focus::change::Change;
use crate::focus::end::{End, incoming};
use crate::focus::label::{label_after, named};
use crate::focus::timer::Timer;

#[test]
fn a_name_lasts_as_long_as_its_countdown() {
    let countdown = Timer::Idle { done: false }.apply(Change::Countdown(600_000), &L, T0);
    let name = || Some("tea".to_string());
    for c in [Change::Pause, Change::Resume, Change::Add(60_000), Change::Seen] {
        assert_eq!(label_after(name(), c, &countdown), name(), "{c:?}");
    }
    assert_eq!(label_after(name(), Change::Countdown(1000), &countdown), None, "a new countdown is not named by the old one");
    assert_eq!(label_after(name(), Change::Stop, &Timer::Idle { done: false }), None);
    let stopwatch = countdown.apply(Change::Stopwatch, &L, T0);
    assert_eq!(label_after(name(), Change::Stopwatch, &stopwatch), None);
}

#[test]
fn the_end_of_a_named_countdown_says_its_name() {
    let end = End::Countdown { total: 900_000 };
    let plain = incoming(end, &L).unwrap();
    let said = named(plain.clone(), end, Some("tea"));
    assert_eq!((said.summary.as_str(), said.body.as_str()), ("Timer done", format!("tea \u{b7} {}", plain.body).as_str()));
    assert_eq!(named(plain.clone(), end, None).body, plain.body);
    let other = End::SetDone { rounds: 4 };
    let done = incoming(other, &L).unwrap();
    assert_eq!(named(done.clone(), other, Some("tea")).body, done.body, "only a countdown has a name");
}
