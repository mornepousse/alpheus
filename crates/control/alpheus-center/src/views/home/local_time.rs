//! `LocalTime`, the wall-clock time and date the dashboard shows.

pub(super) const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
pub(super) const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// The local wall-clock time the dashboard shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime {
    pub hour: u8,
    pub minute: u8,
    /// 0 = Sunday.
    pub weekday: u8,
    pub day: u8,
    /// 0 = January.
    pub month: u8,
}

/// A field of the C library's `tm` as a byte, or None if it does not fit (a value the library
/// should never give).
pub(in crate::views) fn small(value: libc::c_int) -> Option<u8> {
    u8::try_from(value).ok()
}

impl LocalTime {
    /// Now, in the local time zone; `None` when the C library cannot tell.
    pub fn now() -> Option<LocalTime> {
        // SAFETY: time(NULL) reads the clock; localtime_r writes only into the zeroed `tm` owned here.
        let tm = unsafe {
            let t = libc::time(std::ptr::null_mut());
            let mut tm: libc::tm = std::mem::zeroed();
            if libc::localtime_r(&t, &mut tm).is_null() {
                return None;
            }
            tm
        };
        Some(LocalTime {
            hour: small(tm.tm_hour)?,
            minute: small(tm.tm_min)?,
            weekday: small(tm.tm_wday)?,
            day: small(tm.tm_mday)?,
            month: small(tm.tm_mon)?,
        })
    }
}
