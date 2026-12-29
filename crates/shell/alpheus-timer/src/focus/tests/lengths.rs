//! Tests of the Pomodoro's lengths (`lengths.rs`): read from the `[timer]` section.

use crate::focus::lengths::Lengths;
use crate::focus::timer::MINUTE_MS;
use alpheus_config::panels::timer_config::TimerConfig;

#[test]
fn lengths_come_from_the_config() {
    let c = TimerConfig { work: 50, short_break: 10, long_break: 30, rounds: 3, ..Default::default() };
    assert_eq!(Lengths::of(&c), Lengths { work: 50 * MINUTE_MS, short: 10 * MINUTE_MS, long: 30 * MINUTE_MS, rounds: 3 });
}
