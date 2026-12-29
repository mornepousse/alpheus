//! The next instant the local clock reads a given time, as a Unix time.
//!
//! It is how `alpheus-launch --dnd on --until HH:MM` turns a wall-clock time into a Unix time the
//! daemon needs no time zone for.
//!
//! Never:
//! - need a time zone in the daemon: the client turns `HH:MM` into a Unix time, which is what the
//!   daemon stores and compares;
//! - guess a day: a time already past is tomorrow's (docs/cli.md, `--dnd --until`).
//!
//! See: docs/cli.md (`--dnd on --until`), docs/features/notifications.md (a timed
//! do-not-disturb), docs/decisions.md ("A timed do-not-disturb ends on the wall clock").

// The `libc` crate only declares `tzset` for Windows; on Unix it is a standard C function
// (time.h), already linked through the system's C library. `clock` uses this declaration too.
unsafe extern "C" {
    pub(super) fn tzset();
}

/// The wall clock in whole seconds since the Unix epoch; 0 if the clock reads before it.
pub fn unix_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The first instant after `now` (Unix seconds) at which the local clock reads `hour:minute:00`:
/// today when still ahead, else tomorrow. None for an hour above 23, a minute above 59, or when
/// the C library cannot place the time.
///
/// The day is bumped through `tm_mday` and `mktime` (`tm_isdst = -1`, so it picks the zone's
/// rule), never by adding 86,400 s: that stays right across a DST change. A time that a spring
/// change skips lands an hour later, the C library's reading of it.
pub fn next_local(hour: u32, minute: u32, now: i64) -> Option<i64> {
    if hour > 23 || minute > 59 {
        return None;
    }
    // Like `clock::LocalTime::from_epoch`: re-read TZ, so a zone change during a long-lived process is seen.
    // SAFETY: `tzset` takes no argument and only refreshes libc's own zone state.
    unsafe { tzset() };
    // SAFETY: tm is a plain C struct, valid when zero-filled; localtime_r writes into it and keeps
    // no pointer.
    let mut today: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: `now` and `today` live for the duration of the call.
    if unsafe { libc::localtime_r(&now, &mut today) }.is_null() {
        return None;
    }
    today.tm_hour = hour as i32;
    today.tm_min = minute as i32;
    today.tm_sec = 0;
    today.tm_isdst = -1;
    for day in 0..2 {
        let mut tm = today;
        tm.tm_mday += day;
        // SAFETY: `tm` is a valid, initialised struct; mktime normalises it in place.
        let t = unsafe { libc::mktime(&mut tm) };
        if t == -1 {
            return None;
        }
        if t > now {
            return Some(t);
        }
    }
    None
}

/// The hour and minute the local clock reads at `t` (Unix seconds); None when the C library
/// cannot place `t`. The control center's tile reads a timed do-not-disturb's end with it.
pub fn local_hm(t: i64) -> Option<(u32, u32)> {
    // Like `next_local`: re-read TZ, so a zone change during a long-lived process is seen.
    // SAFETY: `tzset` takes no argument and only refreshes libc's own zone state.
    unsafe { tzset() };
    // SAFETY: tm is a plain C struct, valid when zero-filled; localtime_r keeps no pointer.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: `t` and `tm` live for the duration of the call.
    if unsafe { libc::localtime_r(&t, &mut tm) }.is_null() {
        return None;
    }
    Some((u32::try_from(tm.tm_hour).ok()?, u32::try_from(tm.tm_min).ok()?))
}

/// `H:MM` or `HH:MM`, from 0:00 to 23:59.
pub fn parse_clock(s: &str) -> Option<(u32, u32)> {
    let (h, m) = s.split_once(':')?;
    let all_digits = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
    if !(1..=2).contains(&h.len()) || m.len() != 2 || !all_digits(h) || !all_digits(m) {
        return None;
    }
    let (h, m) = (h.parse().ok()?, m.parse().ok()?);
    (h <= 23 && m <= 59).then_some((h, m))
}
