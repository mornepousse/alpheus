//! The clock's tests: the civil calendar, the zone, the directives and the minute tick.
use crate::local_time::clock::*;
use std::time::Duration;

/// Sunday, October 4, 2026, 14:05:09.
const SUN: LocalTime = LocalTime { year: 2026, month: 10, day: 4, weekday: 0, hour: 14, minute: 5, second: 9 };

#[test]
fn civil_days_round_trip_and_known_dates() {
    assert_eq!(days_from_civil(1970, 1, 1), 0);
    assert_eq!(days_from_civil(2000, 3, 1), 11_017);
    assert_eq!(days_from_civil(2026, 10, 4), 20_730);
    assert_eq!(days_from_civil(1969, 12, 31), -1);
    assert_eq!(civil_from_days(20_730), (2026, 10, 4));
    assert_eq!(civil_from_days(days_from_civil(2024, 2, 29)), (2024, 2, 29), "a leap day");
    for d in (-800_000..800_000).step_by(997) {
        let (y, m, day) = civil_from_days(d);
        assert_eq!(days_from_civil(y, m, day), d, "{d}");
    }
}

/// Two minutes apart across midnight: two days.
#[test]
fn local_minutes_count_days_then_the_time_of_day() {
    let before = LocalTime { year: 2026, month: 10, day: 8, weekday: 4, hour: 23, minute: 59, second: 30 };
    let after = LocalTime { year: 2026, month: 10, day: 9, weekday: 5, hour: 0, minute: 1, second: 0 };
    let (b, a) = (local_minutes(&before), local_minutes(&after));
    assert_eq!(a - b, 2);
    assert_eq!((b / DAY_MINUTES, b % DAY_MINUTES), (20_734, 23 * 60 + 59));
    assert_eq!(a / DAY_MINUTES, 20_735);
    assert_eq!(local_minutes(&LocalTime { year: 1960, ..before }), 23 * 60 + 59, "before 1970: day 0");
}

#[test]
fn the_day_and_month_names_are_english() {
    assert_eq!(format("%a %e %b", &SUN), "Sun 4 Oct");
    assert_eq!(format("%A %d %B %Y", &SUN), "Sunday 04 October 2026");
    assert_eq!(format("%H:%M:%S", &SUN), "14:05:09");
    assert_eq!(format("%d/%m 100%%", &SUN), "04/10 100%");
    let feb = LocalTime { month: 2, weekday: 3, ..SUN };
    assert_eq!(format("%a %b", &feb), "Wed Feb");
    let dec = LocalTime { month: 12, weekday: 6, ..SUN };
    assert_eq!(format("%A %B", &dec), "Saturday December");
    assert_eq!(format("", &SUN), "");
}

#[test]
fn an_unknown_directive_makes_the_format_invalid() {
    assert_eq!(validate("%H:%M"), Ok(()));
    assert_eq!(validate("%a %e %b"), Ok(()));
    assert_eq!(validate(""), Ok(()));
    assert!(validate("%H:%Q").unwrap_err().contains("%Q"));
    assert!(validate("%H%").unwrap_err().contains("end"));
}

#[test]
fn tick_at_the_minute_or_the_second() {
    assert_eq!(next_tick(30, 0, false), Duration::from_secs(30) + MARGIN);
    assert_eq!(next_tick(0, 0, false), Duration::from_secs(60) + MARGIN);
    assert_eq!(next_tick(59, 999_000_000, false), Duration::from_millis(1) + MARGIN);
    assert_eq!(next_tick(10, 500_000_000, true), Duration::from_millis(500) + MARGIN);
    assert!(next_tick(60, 2_000_000_000, false) <= Duration::from_secs(1) + MARGIN, "out of bounds: no overflow");
}

#[test]
fn tzset_called_again_on_each_read() {
    // Fixed offsets ("FOO-3" = UTC+3, without a ":") rather than zone
    // names ("Europe/Paris"): no tzdata base needed, the test stays
    // portable (sandbox or CI without /usr/share/zoneinfo). Only THIS
    // function reads TZ (`tzset`, see `from_epoch`, `utc_offset_minutes`); no other test in
    // this suite depends on it, so the risk from writing an environment
    // variable shared across test threads is nil in practice here.
    let before = std::env::var("TZ").ok();
    // SAFETY: only this test reads or writes TZ in this suite.
    unsafe { std::env::set_var("TZ", "FOO-3") }; // UTC+3
    let h1 = LocalTime::from_epoch(1_700_000_000);
    // SAFETY: same.
    unsafe { std::env::set_var("TZ", "BAR2") }; // UTC-2
    let h2 = LocalTime::from_epoch(1_700_000_000);
    assert_eq!(utc_offset_minutes(1_700_000_000), -120, "the offset follows the zone, in minutes east");
    // SAFETY: same.
    unsafe { std::env::set_var("TZ", "FOO-3") };
    assert_eq!(utc_offset_minutes(1_700_000_000), 180);
    assert_ne!(h1.hour, h2.hour, "the timezone changes: without tzset(), the second read would keep the first timezone");
    match before {
        // SAFETY: same.
        Some(v) => unsafe { std::env::set_var("TZ", v) },
        // SAFETY: same.
        None => unsafe { std::env::remove_var("TZ") },
    }
}

#[test]
fn system_local_time_consistent() {
    // 2026-10-15 12:00 UTC: same month and year in any timezone (±14 h).
    let h = LocalTime::from_epoch(1_792_065_600);
    assert_eq!((h.year, h.month), (2026, 10), "{h:?}");
    assert!((14..=16).contains(&h.day), "{h:?}");
    // 2026-10-15 is a Thursday (4); the day before or after depending on timezone.
    assert!((3..=5).contains(&h.weekday), "{h:?}");
    let (m, nanos) = LocalTime::now();
    assert!(m.year >= 2026 && nanos < 1_000_000_000);
}
