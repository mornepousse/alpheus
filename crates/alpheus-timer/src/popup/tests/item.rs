//! Tests of the popup's actions (`item.rs`): which ones each state offers.

use super::support::{T0, idle, paused, running_countdown, running_pomodoro, stopwatch};
use crate::focus::phase::Phase;
use crate::focus::timer::Timer;
use crate::popup::item::{Item, items};

#[test]
fn the_items_follow_the_state() {
    use Item::*;
    assert_eq!(items(&idle()), [Countdown, Pomodoro, Stopwatch]);
    assert_eq!(items(&Timer::Idle { done: true }), [Countdown, Pomodoro, Stopwatch]);
    assert_eq!(items(&running_countdown(T0 + 1000, 1000)), [Pause, Add, Stop]);
    assert_eq!(items(&paused()), [Resume, Add, Stop]);
    assert_eq!(items(&running_pomodoro(Phase::Work, 1)), [Pause, Skip, Stop]);
    assert_eq!(items(&stopwatch()), [Pause, Stop]);
}
