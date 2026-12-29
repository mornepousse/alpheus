//! Tests of the ISO week numbers.

use crate::calendar::dates::iso_week;

#[test]
fn iso_week_numbers_are_right_at_the_edges_of_a_year() {
    assert_eq!(iso_week(2021, 1, 1), 53, "a Friday: the last week of 2020");
    assert_eq!(iso_week(2024, 12, 31), 1, "a Tuesday: the first week of 2025");
    assert_eq!(iso_week(2026, 12, 28), 53, "2026 starts on a Thursday: 53 weeks");
    assert_eq!(iso_week(2026, 1, 1), 1);
    assert_eq!(iso_week(2026, 10, 5), 41);
    assert_eq!(iso_week(2027, 1, 3), 53, "a Sunday: still 2026's last week");
    assert_eq!(iso_week(2027, 1, 4), 1, "the next Monday");
    assert_eq!(iso_week(2022, 1, 1), 52, "a Saturday: still 2021's last week");
    assert_eq!(iso_week(2020, 12, 31), 53, "a Thursday: 2020 has 53 weeks");
    assert_eq!(iso_week(2032, 12, 31), 53, "a Friday: still week 53");
}

/// January and February belong to the year that began in March in the date arithmetic, so the
/// weeks of those two months are checked on their own (three Thursdays: weeks 2, 7 and 9).
#[test]
fn iso_week_numbers_are_right_in_january_and_february() {
    assert_eq!(iso_week(2026, 2, 12), 7, "Thursday 12 February 2026");
    assert_eq!(iso_week(2024, 2, 29), 9, "Thursday 29 February 2024, a leap day");
    assert_eq!(iso_week(2026, 1, 8), 2, "Thursday 8 January 2026");
}
