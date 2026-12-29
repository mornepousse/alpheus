//! The bug report's times, in UTC.

fn utc_tm(secs: u64) -> libc::tm {
    let t = libc::time_t::try_from(secs).unwrap_or(0);
    // SAFETY: gmtime_r writes only into the zeroed `tm` owned here.
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        libc::gmtime_r(&t, &mut tm);
        tm
    }
}

/// "2026-11-21 21:40 UTC".
pub fn utc_stamp(secs: u64) -> String {
    let tm = utc_tm(secs);
    format!("{:04}-{:02}-{:02} {:02}:{:02} UTC", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min)
}

/// "21:02:11" in UTC (the report says UTC once, in its first line).
pub fn utc_clock(secs: u64) -> String {
    let tm = utc_tm(secs);
    format!("{:02}:{:02}:{:02}", tm.tm_hour, tm.tm_min, tm.tm_sec)
}

/// "Nov 20 14:02" in UTC.
pub fn utc_month_day(secs: u64) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let tm = utc_tm(secs);
    format!("{} {:>2} {:02}:{:02}", MONTHS[usize::try_from(tm.tm_mon).unwrap_or(0) % 12], tm.tm_mday, tm.tm_hour, tm.tm_min)
}
