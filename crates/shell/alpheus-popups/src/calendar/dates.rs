//! Day counts and ISO weeks of the Gregorian calendar, with no date crate.

/// Days since 1970-01-01 of a proleptic Gregorian date (Howard Hinnant's `days_from_civil`);
/// `day` may run past the month's end or below 1.
///
/// The year is counted from March, so that the leap day, 29 February, falls at the end of the shifted year.
pub(super) fn days_from_civil(year: i32, month: u8, day: i32) -> i64 {
    let y = if month <= 2 { i64::from(year) - 1 } else { i64::from(year) };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(month);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The date of a day count since 1970-01-01 (Hinnant's `civil_from_days`).
pub(super) fn civil_from_days(z: i64) -> (i32, u8, u8) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let month = (if mp < 10 { mp + 3 } else { mp - 9 }) as u8;
    // January and February belong to the year that started in March: add it back.
    let year = if month <= 2 { yoe + era * 400 + 1 } else { yoe + era * 400 };
    (year as i32, month, day)
}

/// Weekday of a day count, 0 = Sunday (1970-01-01 was a Thursday).
pub(super) fn weekday(days: i64) -> u8 {
    (days + 4).rem_euclid(7) as u8
}

/// ISO 8601 week number: weeks start on Monday, week 1 holds the year's first Thursday (so
/// 1 January can be in week 52 or 53, and 31 December in week 1).
pub fn iso_week(year: i32, month: u8, day: u8) -> u8 {
    let days = days_from_civil(year, month, i32::from(day));
    // Monday = 1 … Sunday = 7.
    let iso_weekday = match weekday(days) {
        0 => 7,
        w => i64::from(w),
    };
    // The Thursday of this date's week decides its year; its week is the number of that
    // Thursday's ordinal day, by sevens.
    let thursday = days - iso_weekday + 4;
    let (thursday_year, _, _) = civil_from_days(thursday);
    ((thursday - days_from_civil(thursday_year, 1, 1)) / 7 + 1) as u8
}
