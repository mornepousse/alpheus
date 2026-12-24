//! `Month`, a month of a year: its length, its first weekday and its neighbours.

use crate::calendar::dates::{days_from_civil, weekday};
use alpheus_base::sys::clock::LocalTime;

/// A month of a year.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Month {
    pub year: i32,
    /// 1 to 12.
    pub month: u8,
}

impl Month {
    /// The month `t` is in.
    pub fn of(t: &LocalTime) -> Month {
        Month { year: t.year, month: t.month.clamp(1, 12) }
    }

    /// `n` months later (earlier when negative).
    pub(super) fn add(self, n: i32) -> Month {
        // Months counted from year 0 (January = 0), so that the year and the month come back by
        // division and remainder (`div_euclid` and `rem_euclid` round towards minus infinity, so
        // a negative count still gives a month from 1 to 12).
        let index = i64::from(self.year) * 12 + i64::from(self.month) - 1 + i64::from(n);
        // The clamp keeps the year inside an `i32` at the far ends.
        let year = index.div_euclid(12).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        Month { year, month: index.rem_euclid(12) as u8 + 1 }
    }

    /// The month after this one.
    pub fn next(self) -> Month {
        self.add(1)
    }

    /// The month before this one.
    pub fn previous(self) -> Month {
        self.add(-1)
    }

    /// How many days the month has (29 for a leap February).
    pub fn days(self) -> u8 {
        match self.month {
            2 if is_leap(self.year) => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        }
    }

    /// Weekday of its first day, 0 = Sunday.
    pub fn first_weekday(self) -> u8 {
        weekday(days_from_civil(self.year, self.month, 1))
    }
}

/// Whether `year` is a leap year in the Gregorian calendar: divisible by 4, except centuries that
/// are not divisible by 400.
fn is_leap(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}
