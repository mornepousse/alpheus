//! The week's first day, read from the locale (glibc's LC_TIME).

use crate::calendar::{
    dates::{days_from_civil, weekday},
    month::Month,
};
use std::ffi::CStr;

/// Monday, with 0 = Sunday: the first day of the week when the locale says nothing usable (C or
/// POSIX, or unreadable), as in ISO 8601. See docs/decisions.md, "The calendar's first day comes
/// from the locale, read at each open".
pub const MONDAY: u8 = 1;

// glibc's langinfo.h, LC_TIME = 2: _NL_ITEM(LC_TIME, index) = (2 << 16) | index (checked against
// glibc 2.44's header; the libc crate does not define these three).
/// `_NL_TIME_WEEK_1STDAY`: an integer YYYYMMDD in the pointer's place.
const NL_TIME_WEEK_1STDAY: libc::nl_item = 0x20066;

/// `_NL_TIME_FIRST_WEEKDAY`: a `char*` whose first byte is 1-based.
const NL_TIME_FIRST_WEEKDAY: libc::nl_item = 0x20068;

/// `_NL_LOCALE_NAME(LC_TIME)`: `_NL_ITEM(LC_TIME, 0xffff)`.
const NL_LOCALE_NAME_TIME: libc::nl_item = 0x2ffff;

/// glibc's rule: `week_1stday` (YYYYMMDD) is a known day, and `first_weekday` (1-based) counts from
/// it, which gives the first day of the week, with 0 = Sunday. Anything unreadable (a date that
/// does not exist, a count outside 1 to 7) gives Monday.
pub fn first_day_from(week_1stday: u32, first_weekday: u8) -> u8 {
    let (year, month, day) = ((week_1stday / 10_000) as i32, (week_1stday / 100 % 100) as u8, (week_1stday % 100) as u8);
    let valid_day = (1..=12).contains(&month) && day >= 1 && day <= Month { year, month }.days();
    if !valid_day || !(1..=7).contains(&first_weekday) {
        return MONDAY;
    }
    (weekday(days_from_civil(year, month, i32::from(day))) + first_weekday - 1) % 7
}

/// `C`, `POSIX`, `C.UTF-8`…: the portable locale, which says Sunday only because it says nothing
/// (so the calendar uses Monday then).
pub(super) fn is_c_locale(name: &str) -> bool {
    name == "C" || name == "POSIX" || name.starts_with("C.")
}

/// The locale's first day of the week (LC_TIME, read like `setlocale(LC_ALL, "")` would: LC_ALL,
/// LC_TIME, LANG), through newlocale, nl_langinfo_l and freelocale: thread-safe, and no global
/// locale is changed. glibc keeps the locale archive mapped after the first call to
/// `newlocale(…, "")`, so later calls only touch the handful of pages this locale's data lives on,
/// not a fresh load of the archive. Monday for C or POSIX, or when unreadable. See
/// docs/decisions.md, "The calendar's first day comes from the locale, read at each open".
// An `unsafe` block lets the code call C functions the compiler cannot check; each one below says
// why it is sound.
pub fn locale_first_day() -> u8 {
    // SAFETY: newlocale(3) with a valid mask, a NUL-terminated name and no
    // base locale; null on failure, checked.
    let locale = unsafe { libc::newlocale(libc::LC_TIME_MASK, c"".as_ptr(), std::ptr::null_mut()) };
    if locale.is_null() {
        return MONDAY;
    }
    // SAFETY: `locale` is a valid locale object until freelocale below; the
    // name and first-weekday items are NUL-terminated strings owned by it,
    // read before it is freed; the week_1stday item is an integer stored in
    // the pointer itself, never dereferenced.
    let day = unsafe {
        let name = libc::nl_langinfo_l(NL_LOCALE_NAME_TIME, locale);
        if name.is_null() || is_c_locale(&CStr::from_ptr(name).to_string_lossy()) {
            MONDAY
        } else {
            // `_NL_TIME_WEEK_1STDAY` is stored as an `unsigned int` packed into
            // the pointer's bytes (glibc's `union { const char *string; unsigned
            // int word; }`), not sign/zero-extended into it: `as usize as u32`
            // would assume little-endian and read garbage on a big-endian
            // target. Reading the first 4 bytes in native order works on both
            // 32- and 64-bit pointers and on either endianness.
            let bytes = (libc::nl_langinfo_l(NL_TIME_WEEK_1STDAY, locale) as usize).to_ne_bytes();
            let [b0, b1, b2, b3, ..] = bytes;
            let week_1stday = u32::from_ne_bytes([b0, b1, b2, b3]);
            let first_weekday = libc::nl_langinfo_l(NL_TIME_FIRST_WEEKDAY, locale);
            if first_weekday.is_null() { MONDAY } else { first_day_from(week_1stday, *first_weekday as u8) }
        }
    };
    // SAFETY: the locale newlocale gave us, freed once, never used after.
    unsafe { libc::freelocale(locale) };
    day
}
