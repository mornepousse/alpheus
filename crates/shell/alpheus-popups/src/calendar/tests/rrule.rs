//! Tests of RFC 5545 `RRULE` parsing and month-window recurrence expansion.

use crate::calendar::dates::{civil_from_days, days_from_civil};
use crate::calendar::rrule::RRule;

fn day(y: i32, m: u8, d: u8) -> i64 {
    days_from_civil(y, m, i32::from(d))
}

fn oct_2026(rule: &RRule, start: (i32, u8, u8), exdates: &[(i32, u8, u8)]) -> Vec<u8> {
    let ex: Vec<i64> = exdates.iter().map(|&(y, m, d)| day(y, m, d)).collect();
    rule.occurrences_in(day(start.0, start.1, start.2), 1, &ex, day(2026, 10, 1), day(2026, 10, 31))
        .into_iter()
        .map(|d| civil_from_days(d).2)
        .collect()
}

#[test]
fn weekly_byday_with_interval_and_exdate() {
    // Every 2 weeks on Monday and Wednesday starting Mon 5 Oct 2026; skip Wed 7 Oct.
    let r = RRule::parse("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE").unwrap();
    assert_eq!(oct_2026(&r, (2026, 10, 5), &[(2026, 10, 7)]), [5, 19, 21]);
}

#[test]
fn daily_rule_from_decades_ago_jumps_directly_to_target_month() {
    // Started 1 Jan 1990 every 10 days: must not hit MAX_STEPS or spin.
    let r = RRule::parse("FREQ=DAILY;INTERVAL=10").unwrap();
    let days = oct_2026(&r, (1990, 1, 1), &[]);
    assert_eq!(days.len(), 3, "three 10-day occurrences in a 31-day month: {days:?}");
    for d in days {
        assert_eq!((day(2026, 10, d) - day(1990, 1, 1)) % 10, 0);
    }
}

#[test]
fn monthly_ordinal_byday_and_negative_bymonthday() {
    // 2nd Monday and last Friday of October 2026: Oct 12 and Oct 30.
    let ordinal = RRule::parse("FREQ=MONTHLY;BYDAY=2MO,-1FR").unwrap();
    assert_eq!(oct_2026(&ordinal, (2026, 1, 1), &[]), [12, 30]);

    // Last day of the month: 31 in October, 28 in February 2027.
    let last_day = RRule::parse("FREQ=MONTHLY;BYMONTHDAY=-1").unwrap();
    assert_eq!(oct_2026(&last_day, (2026, 1, 31), &[]), [31]);
    let feb = last_day.occurrences_in(day(2026, 1, 31), 1, &[], day(2027, 2, 1), day(2027, 2, 28));
    assert_eq!(feb, [day(2027, 2, 28)]);
}

#[test]
fn yearly_birthday_and_count_and_until_bounds() {
    // Annual event started 2000-10-15 shows on 15 Oct 2026.
    let bday = RRule::parse("FREQ=YEARLY").unwrap();
    assert_eq!(oct_2026(&bday, (2000, 10, 15), &[]), [15]);

    // COUNT limits total occurrences (starting 1 Oct, every week, COUNT=3 -> 1, 8, 15).
    let counted = RRule::parse("FREQ=WEEKLY;COUNT=3").unwrap();
    assert_eq!(oct_2026(&counted, (2026, 10, 1), &[]), [1, 8, 15]);

    // UNTIL stops at 2026-10-15 inclusive.
    let bounded = RRule::parse("FREQ=WEEKLY;UNTIL=20261015T235959Z").unwrap();
    assert_eq!(oct_2026(&bounded, (2026, 10, 1), &[]), [1, 8, 15]);
}

#[test]
fn malformed_rrule_is_rejected_without_panicking() {
    assert_eq!(RRule::parse(""), None);
    assert_eq!(RRule::parse("INTERVAL=2"), None);
    assert_eq!(RRule::parse("FREQ=SECONDLY"), None);
    // INTERVAL=0 is clamped to 1 rather than dividing by zero.
    let clamped = RRule::parse("FREQ=DAILY;INTERVAL=0;COUNT=2").unwrap();
    assert_eq!(oct_2026(&clamped, (2026, 10, 5), &[]), [5, 6]);
}

#[test]
fn damaged_rrule_never_panics() {
    let samples = [
        "FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE;WKST=SU;UNTIL=20271231T235959Z",
        "FREQ=MONTHLY;BYDAY=2MO,-1FR;COUNT=4294967295",
        "FREQ=YEARLY;INTERVAL=4294967295;BYMONTH=2,12;BYMONTHDAY=-31,31;UNTIL=99991231",
        "FREQ=DAILY;INTERVAL=10",
    ];
    let expand = |text: &str| {
        let rule = RRule::parse(text);
        if let Some(rule) = &rule {
            for start in [day(0, 1, 1), day(2026, 10, 5), day(9999, 12, 31)] {
                rule.occurrences_in(start, 366, &[], day(2026, 10, 1), day(2026, 10, 31));
            }
        }
        rule
    };
    for sample in samples {
        assert!(expand(sample).is_some());
        for end in 0..sample.len() {
            let rule = expand(&sample[..end]);
            assert!(end >= "FREQ=DAILY".len() || rule.is_none(), "a rule without a frequency was accepted");
        }
        for at in 0..sample.len() {
            for byte in [&[0x00][..], &[0xFF], "é".as_bytes()] {
                let mut bad = sample.as_bytes().to_vec();
                bad.splice(at..=at, byte.iter().copied());
                expand(&String::from_utf8_lossy(&bad));
            }
        }
    }
}

/// A 1 MiB `.ics` line can repeat a `BYDAY` or `BYMONTHDAY` item hundreds of thousands of times;
/// expanding each copy over every period would freeze the bar, so repeats are kept once.
#[test]
fn repeated_by_items_are_kept_once() {
    let days = format!("FREQ=WEEKLY;BYDAY={}FR", "MO,".repeat(100_000));
    let rule = RRule::parse(&days).unwrap();
    assert_eq!(rule.by_day.len(), 2, "MO and FR, each once");
    let month_days = format!("FREQ=MONTHLY;BYMONTHDAY={}-1", "15,".repeat(100_000));
    let rule = RRule::parse(&month_days).unwrap();
    assert_eq!(rule.by_month_day, [15, -1]);
    let months = format!("FREQ=YEARLY;BYMONTH={}12", "3,".repeat(100_000));
    let rule = RRule::parse(&months).unwrap();
    assert_eq!(rule.by_month.len(), 2, "March and December, each once");
}
