//! `LocalMinute`, a minute of a day in local time, with its offset from UTC.

use super::window::DAY;
use alpheus_base::sys::clock::{civil_from_days, days_from_civil};

/// A minute of a local day, with the offset of that day's clock (minutes east of UTC).
///
/// Two of them are compared as instants (`instant`), never as wall-clock minutes: a hold set before
/// the clocks change is read on the new clock. A `LocalMinute` the model gives back (a hold's end,
/// the row's end time) carries the offset of the `now` it was asked with, so it can be one hour off
/// across a change of the clocks. Compare through `instant()`, never by subtracting local minutes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalMinute {
    pub date: (i32, u8, u8),
    /// 0 to 1439.
    pub minute: u16,
    pub offset: i32,
}

impl LocalMinute {
    /// Minutes of the local clock since 1970.
    fn stamp(&self) -> i64 {
        days_from_civil(self.date.0, self.date.1, self.date.2) * i64::from(DAY) + i64::from(self.minute)
    }

    /// The moment, in minutes since 1970 UTC: what two of them are compared and ordered by.
    pub fn instant(&self) -> i64 {
        self.stamp() - i64::from(self.offset)
    }

    /// The local minute of an instant on a clock `offset` minutes east of UTC.
    pub(super) fn from_instant(instant: i64, offset: i32) -> LocalMinute {
        let local = instant + i64::from(offset);
        let days = local.div_euclid(i64::from(DAY));
        LocalMinute { date: civil_from_days(days), minute: local.rem_euclid(i64::from(DAY)) as u16, offset }
    }

    pub(super) fn at_minute(&self, days_later: i64, minute: u16) -> LocalMinute {
        let days = days_from_civil(self.date.0, self.date.1, self.date.2) + days_later;
        LocalMinute { date: civil_from_days(days), minute, offset: self.offset }
    }
}
