//! Tests of the position computed from a reading, and of the clock's text.

use crate::media::position::clock;
use crate::media::position::position_now;
use crate::media::tests::support::player_with_position;
use std::time::Duration;
use std::time::Instant;

#[test]
fn the_position_runs_at_the_rate_while_playing_and_is_clamped() {
    let t0 = Instant::now();
    let later = t0 + Duration::from_secs(10);
    assert_eq!(position_now(&player_with_position("Playing", Some(300_000_000), 1.0, 5_000_000, t0), later), Some(15_000_000));
    assert_eq!(position_now(&player_with_position("Playing", Some(300_000_000), 2.0, 5_000_000, t0), later), Some(25_000_000), "rate 2");
    assert_eq!(
        position_now(&player_with_position("Paused", Some(300_000_000), 1.0, 5_000_000, t0), later),
        Some(5_000_000),
        "paused: still"
    );
    assert_eq!(
        position_now(&player_with_position("Playing", Some(12_000_000), 1.0, 5_000_000, t0), later),
        Some(12_000_000),
        "clamped to the length"
    );
    assert_eq!(position_now(&player_with_position("Playing", None, 1.0, 5_000_000, t0), later), None, "unknown length");
    assert_eq!(
        position_now(&player_with_position("Playing", Some(300_000_000), 1.0, 5_000_000, later), t0),
        Some(5_000_000),
        "a clock behind the sync"
    );
    let mut unsynced = player_with_position("Playing", Some(300_000_000), 1.0, 0, t0);
    unsynced.position = None;
    assert_eq!(position_now(&unsynced, later), None, "never read");
}

#[test]
fn clock_is_minutes_then_hours() {
    assert_eq!(clock(0), "0:00");
    assert_eq!(clock(102_000_000), "1:42");
    assert_eq!(clock(355_999_999), "5:55");
    assert_eq!(clock(3_599_000_000), "59:59");
    assert_eq!(clock(3_600_000_000), "1:00:00");
    assert_eq!(clock(37_230_000_000), "10:20:30");
    assert_eq!(clock(u64::MAX), "5124095576:01:49");
}
