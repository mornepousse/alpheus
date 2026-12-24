//! Tests of the locale's rule for the week's first day.

use crate::calendar::{
    locale::{MONDAY, first_day_from, is_c_locale},
    tests::support::SUNDAY,
};

#[test]
fn the_first_day_comes_from_the_locale_fields_and_unreadable_ones_give_monday() {
    // glibc's locales all say 19971130 (a Sunday) then count from 1.
    assert_eq!(first_day_from(19971130, 1), SUNDAY, "en_US");
    assert_eq!(first_day_from(19971130, 2), MONDAY, "fr_FR");
    assert_eq!(first_day_from(19971130, 7), 6, "Saturday");
    assert_eq!(first_day_from(19971201, 1), MONDAY, "another known day: 1 December 1997 was a Monday");
    for (week_1stday, first_weekday) in [(19971130, 0), (19971130, 8), (19971332, 1), (0, 1)] {
        assert_eq!(first_day_from(week_1stday, first_weekday), MONDAY, "unreadable {week_1stday} {first_weekday}: Monday");
    }
    assert!(is_c_locale("C") && is_c_locale("POSIX") && is_c_locale("C.UTF-8"));
    assert!(!is_c_locale("fr_FR.UTF-8") && !is_c_locale("en_US.UTF-8") && !is_c_locale("ca_ES.UTF-8"));
}
