//! Tests of a month's length and of its neighbours.

use crate::calendar::{locale::MONDAY, month::Month, popup::Calendar, tests::support::TODAY};

#[test]
fn months_scroll_across_years() {
    let dec = Month { year: 2026, month: 12 };
    assert_eq!(dec.next(), Month { year: 2027, month: 1 });
    assert_eq!(Month { year: 2026, month: 1 }.previous(), Month { year: 2025, month: 12 });
    let mut c = Calendar::new(&TODAY, MONDAY, false);
    assert!(c.scroll(27));
    assert_eq!(c.shown, Month { year: 2029, month: 1 });
    assert!(c.scroll(-40));
    assert_eq!(c.shown, Month { year: 2025, month: 9 });
    assert!(!c.scroll(0), "no move: nothing to repaint");
    assert_eq!(Month::of(&TODAY).first_weekday(), 4, "1 October 2026: a Thursday");
}

#[test]
fn february_has_29_days_only_in_leap_years() {
    let feb = |year| Month { year, month: 2 }.days();
    assert_eq!((feb(2024), feb(2026), feb(1900), feb(2000), feb(2100)), (29, 28, 28, 29, 28));
    assert_eq!((Month { year: 2026, month: 4 }.days(), Month { year: 2026, month: 12 }.days()), (30, 31));
}
