//! World clocks for the calendar popup: pure-Rust RFC 8536 TZif and POSIX TZ parsing, read from
//! the system zoneinfo database only when the popup opens.
//!
//! Never:
//! - mutate `TZ` or any environment variable;
//! - keep zone data after the calendar closes;
//! - start a thread, run a command or touch the network.
//!
//! See: docs/features/calendar.md, docs/configuration.md (`[clock] zones`).

use crate::calendar::dates::{civil_from_days, days_from_civil};
use crate::calendar::month::Month;
use alpheus_base::text::clean;
use alpheus_common::files::read::open_regular;
use alpheus_config::modules::clock_config::{MAX_ZONES, is_valid_zone_name};
use std::io::Read as _;
use std::path::{Path, PathBuf};

/// Maximum size of a single TZif file read from disk (real files are 1 to 4 KiB).
const MAX_TZIF_BYTES: u64 = 64 * 1024;

/// Header caps so a corrupt TZif file never allocates unbounded memory.
const MAX_TRANSITIONS: usize = 16_384;
const MAX_TYPES: usize = 256;
const MAX_LEAPS: usize = 4_096;
const MAX_CHARS: usize = 4_096;

/// One parsed `[clock] zones` entry: display label and IANA zone name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoneSpec {
    pub label: String,
    pub zone: String,
}

impl ZoneSpec {
    /// Parses `"America/New_York"` or `"NYC=America/New_York"`. Returns `None` if the zone name is
    /// unsafe or a custom label is empty.
    pub fn parse(entry: &str) -> Option<ZoneSpec> {
        let (raw_label, zone) = match entry.split_once('=') {
            Some((l, z)) => (Some(l), z),
            None => (None, entry),
        };
        if !is_valid_zone_name(zone) {
            return None;
        }
        let label = match raw_label {
            Some(l) => {
                let cleaned = clean(l);
                let trimmed = cleaned.trim();
                if trimmed.is_empty() {
                    return None;
                }
                trimmed.to_string()
            }
            None => default_label(zone),
        };
        Some(ZoneSpec { label, zone: zone.to_string() })
    }
}

/// Last path segment of an IANA name, underscores turned into spaces (`"America/New_York"` -> `"New York"`).
fn default_label(zone: &str) -> String {
    let tail = zone.rsplit('/').next().unwrap_or(zone);
    clean(&tail.replace('_', " "))
}

/// One resolved world clock line ready to paint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldClock {
    pub label: String,
    /// `(hour, minute, day_delta)` relative to the local calendar day, or `None` when the zone
    /// could not be read.
    pub time: Option<(u8, u8, i8)>,
}

/// A loaded zone held by an open `Calendar` and dropped when the popup closes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedZone {
    pub label: String,
    tz: Option<TzData>,
}

impl LoadedZone {
    /// Builds a zone directly (used by callers and tests with in-memory `TzData`).
    pub fn new(label: String, tz: Option<TzData>) -> LoadedZone {
        LoadedZone { label, tz }
    }

    /// Formats this zone's time at `unix_secs` relative to `local_today`.
    pub fn resolve(&self, unix_secs: i64, local_today: (i32, u8, u8)) -> WorldClock {
        let time = self.tz.as_ref().map(|tz| {
            let offset = i64::from(tz.offset_at(unix_secs));
            let local_secs = unix_secs.saturating_add(offset);
            let days = local_secs.div_euclid(86_400);
            let rem = local_secs.rem_euclid(86_400);
            let hour = (rem / 3_600) as u8;
            let minute = ((rem % 3_600) / 60) as u8;
            let today_days = days_from_civil(local_today.0, local_today.1, i32::from(local_today.2));
            let delta = (days - today_days).clamp(-2, 2) as i8;
            (hour, minute, delta)
        });
        WorldClock { label: self.label.clone(), time }
    }
}

/// Parsed transitions and optional POSIX TZ footer of one IANA time zone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TzData {
    transitions: Vec<(i64, i32)>,
    initial_offset: i32,
    footer: Option<PosixTz>,
}

impl TzData {
    /// Fixed UTC (zero offset).
    pub fn utc() -> TzData {
        TzData { transitions: Vec::new(), initial_offset: 0, footer: None }
    }

    /// Fixed offset in seconds east of UTC (used in tests and fixed zones).
    pub fn fixed(offset_secs: i32) -> TzData {
        TzData { transitions: Vec::new(), initial_offset: offset_secs, footer: None }
    }

    /// Parses an RFC 8536 TZif byte stream (version 1, 2 or 3).
    pub fn parse_tzif(bytes: &[u8]) -> Option<TzData> {
        let h1 = parse_header(bytes, 0)?;
        if matches!(h1.version, b'2' | b'3') {
            let v1_body = body_len(&h1, false)?;
            let h2_off = 44usize.checked_add(v1_body)?;
            let h2 = parse_header(bytes, h2_off)?;
            parse_block(bytes, h2_off.checked_add(44)?, &h2, true)
        } else if h1.version == 0 {
            parse_block(bytes, 44, &h1, false)
        } else {
            None
        }
    }

    /// UTC offset in seconds east of UTC at `unix_secs`.
    pub fn offset_at(&self, unix_secs: i64) -> i32 {
        let Some(&(first_t, _)) = self.transitions.first() else {
            return self.footer.as_ref().map_or(self.initial_offset, |f| f.offset_at(unix_secs));
        };
        if unix_secs < first_t {
            return self.initial_offset;
        }
        if let Some(&(last_t, _)) = self.transitions.last()
            && unix_secs >= last_t
            && let Some(ref f) = self.footer
        {
            return f.offset_at(unix_secs);
        }
        let idx = self.transitions.partition_point(|&(t, _)| t <= unix_secs);
        idx.checked_sub(1).and_then(|i| self.transitions.get(i)).map_or(self.initial_offset, |&(_, off)| off)
    }

    /// Converts a wall-clock date/time in this zone to a Unix timestamp in seconds.
    pub fn local_to_utc(&self, year: i32, month: u8, day: u8, hour: u8, minute: u8, second: u8) -> i64 {
        let naive = days_from_civil(year, month, i32::from(day))
            .saturating_mul(86_400)
            .saturating_add(i64::from(hour) * 3_600 + i64::from(minute) * 60 + i64::from(second));
        let off1 = i64::from(self.offset_at(naive));
        let utc1 = naive.saturating_sub(off1);
        let off2 = i64::from(self.offset_at(utc1));
        naive.saturating_sub(off2)
    }
}

/// Loads all configured `[clock] zones` entries from the system zoneinfo database.
pub fn load_zones(entries: &[String]) -> Vec<LoadedZone> {
    let roots = zoneinfo_roots();
    load_zones_from(entries, &roots)
}

/// Loads `entries` looking up zoneinfo files under `roots` in order.
pub(crate) fn load_zones_from(entries: &[String], roots: &[PathBuf]) -> Vec<LoadedZone> {
    entries
        .iter()
        .take(MAX_ZONES)
        .filter_map(|e| ZoneSpec::parse(e))
        .map(|spec| {
            let tz = load_zone_from_roots(&spec.zone, roots);
            LoadedZone { label: spec.label, tz }
        })
        .collect()
}

/// Loads one IANA zone by name from the system zoneinfo directories.
pub fn load_zone(name: &str) -> Option<TzData> {
    let roots = zoneinfo_roots();
    load_zone_from_roots(name, &roots)
}

/// Loads one IANA zone by name from `roots` in order.
pub(crate) fn load_zone_from_roots(name: &str, roots: &[PathBuf]) -> Option<TzData> {
    if !is_valid_zone_name(name) {
        return None;
    }
    if matches!(name, "UTC" | "Etc/UTC" | "GMT" | "Etc/GMT" | "UCT" | "Etc/UCT") {
        return Some(TzData::utc());
    }
    for root in roots {
        let candidate = root.join(name);
        if let Some(data) = read_tzif_file(&candidate) {
            return Some(data);
        }
    }
    None
}

fn zoneinfo_roots() -> Vec<PathBuf> {
    let mut roots = Vec::with_capacity(3);
    if let Some(tzdir) = std::env::var_os("TZDIR") {
        let p = PathBuf::from(tzdir);
        if p.is_absolute() {
            roots.push(p);
        }
    }
    roots.push(PathBuf::from("/etc/zoneinfo"));
    roots.push(PathBuf::from("/usr/share/zoneinfo"));
    roots
}

fn read_tzif_file(path: &Path) -> Option<TzData> {
    let file = open_regular(path).ok()?;
    let mut buf = Vec::new();
    file.take(MAX_TZIF_BYTES + 1).read_to_end(&mut buf).ok()?;
    if buf.len() as u64 > MAX_TZIF_BYTES {
        return None;
    }
    TzData::parse_tzif(&buf)
}

struct TzHeader {
    version: u8,
    isutcnt: usize,
    isstdcnt: usize,
    leapcnt: usize,
    timecnt: usize,
    typecnt: usize,
    charcnt: usize,
}

fn parse_header(bytes: &[u8], off: usize) -> Option<TzHeader> {
    let h = bytes.get(off..off.checked_add(44)?)?;
    if !h.starts_with(b"TZif") {
        return None;
    }
    let version = *h.get(4)?;
    let isutcnt = read_u32_be(h, 20)? as usize;
    let isstdcnt = read_u32_be(h, 24)? as usize;
    let leapcnt = read_u32_be(h, 28)? as usize;
    let timecnt = read_u32_be(h, 32)? as usize;
    let typecnt = read_u32_be(h, 36)? as usize;
    let charcnt = read_u32_be(h, 40)? as usize;
    if typecnt == 0
        || typecnt > MAX_TYPES
        || timecnt > MAX_TRANSITIONS
        || leapcnt > MAX_LEAPS
        || charcnt > MAX_CHARS
        || isstdcnt > MAX_TYPES
        || isutcnt > MAX_TYPES
    {
        return None;
    }
    Some(TzHeader { version, isutcnt, isstdcnt, leapcnt, timecnt, typecnt, charcnt })
}

fn body_len(h: &TzHeader, wide: bool) -> Option<usize> {
    let time_sz = if wide { 8usize } else { 4 };
    let leap_sz = if wide { 12usize } else { 8 };
    h.timecnt
        .checked_mul(time_sz)?
        .checked_add(h.timecnt)?
        .checked_add(h.typecnt.checked_mul(6)?)?
        .checked_add(h.charcnt)?
        .checked_add(h.leapcnt.checked_mul(leap_sz)?)?
        .checked_add(h.isstdcnt)?
        .checked_add(h.isutcnt)
}

fn parse_block(bytes: &[u8], off: usize, h: &TzHeader, wide: bool) -> Option<TzData> {
    let time_sz = if wide { 8usize } else { 4 };
    let times_len = h.timecnt.checked_mul(time_sz)?;
    let times_end = off.checked_add(times_len)?;
    let idx_end = times_end.checked_add(h.timecnt)?;
    let types_end = idx_end.checked_add(h.typecnt.checked_mul(6)?)?;
    let total_end = off.checked_add(body_len(h, wide)?)?;
    if total_end > bytes.len() {
        return None;
    }

    let times_slice = bytes.get(off..times_end)?;
    let idx_slice = bytes.get(times_end..idx_end)?;
    let types_slice = bytes.get(idx_end..types_end)?;

    let mut offsets = Vec::with_capacity(h.typecnt);
    let mut initial_offset = None;
    for i in 0..h.typecnt {
        let base = i.checked_mul(6)?;
        let utoff = read_i32_be(types_slice, base)?;
        let is_dst = *types_slice.get(base.checked_add(4)?)? != 0;
        if !is_dst && initial_offset.is_none() {
            initial_offset = Some(utoff);
        }
        offsets.push(utoff);
    }
    let initial_offset = initial_offset.or_else(|| offsets.first().copied())?;

    let mut transitions = Vec::with_capacity(h.timecnt);
    for (i, &ti_byte) in idx_slice.iter().enumerate() {
        let at = i.checked_mul(time_sz)?;
        let t = if wide { read_i64_be(times_slice, at)? } else { i64::from(read_i32_be(times_slice, at)?) };
        let utoff = *offsets.get(usize::from(ti_byte))?;
        transitions.push((t, utoff));
    }

    let footer = if wide { bytes.get(total_end..).and_then(parse_footer) } else { None };
    Some(TzData { transitions, initial_offset, footer })
}

fn parse_footer(rest: &[u8]) -> Option<PosixTz> {
    let inner = rest.strip_prefix(b"\n")?;
    let line_end = inner.iter().position(|&b| b == b'\n')?;
    let s = std::str::from_utf8(inner.get(..line_end)?).ok()?.trim();
    if s.is_empty() {
        return None;
    }
    PosixTz::parse(s)
}

fn read_u32_be(slice: &[u8], off: usize) -> Option<u32> {
    let b: [u8; 4] = slice.get(off..off.checked_add(4)?)?.try_into().ok()?;
    Some(u32::from_be_bytes(b))
}

fn read_i32_be(slice: &[u8], off: usize) -> Option<i32> {
    let b: [u8; 4] = slice.get(off..off.checked_add(4)?)?.try_into().ok()?;
    Some(i32::from_be_bytes(b))
}

fn read_i64_be(slice: &[u8], off: usize) -> Option<i64> {
    let b: [u8; 8] = slice.get(off..off.checked_add(8)?)?.try_into().ok()?;
    Some(i64::from_be_bytes(b))
}

/// POSIX TZ string from a TZif v2/v3 footer (`EST5EDT,M3.2.0,M11.1.0`, `CET-1CEST,M3.5.0,M10.5.0/3`).
#[derive(Debug, Clone, PartialEq, Eq)]
struct PosixTz {
    /// Standard offset in seconds east of UTC (sign already flipped from POSIX convention).
    std_offset: i32,
    dst: Option<PosixDst>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PosixDst {
    dst_offset: i32,
    start: DstRule,
    end: DstRule,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DstRule {
    date: DstDate,
    /// Transition time of day in seconds (POSIX allows negative and >= 24h values).
    time_secs: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DstDate {
    /// `Mm.w.d`: month 1..=12, week 1..=5 (5 = last), weekday 0 = Sunday .. 6 = Saturday.
    MonthWeekDay { month: u8, week: u8, weekday: u8 },
    /// `Jn`: 1-based Julian day ignoring February 29 (1..=365).
    JulianNoLeap(u16),
    /// `n`: 0-based Julian day counting February 29 (0..=365).
    JulianZero(u16),
}

impl PosixTz {
    fn parse(s: &str) -> Option<PosixTz> {
        let rest = skip_tz_name(s)?;
        let (std_raw, rest) = parse_signed_hms(rest, false)?;
        // POSIX offsets are west of UTC; negate to get east of UTC.
        let std_offset = std_raw.checked_neg()?;
        if rest.is_empty() {
            return Some(PosixTz { std_offset, dst: None });
        }
        let rest = skip_tz_name(rest)?;
        let (dst_offset, rest) = if rest.starts_with(',') || rest.is_empty() {
            (std_offset.checked_add(3_600)?, rest)
        } else {
            let (raw, r) = parse_signed_hms(rest, false)?;
            (raw.checked_neg()?, r)
        };
        let rest = rest.strip_prefix(',')?;
        let (start_str, end_str) = rest.split_once(',')?;
        let start = DstRule::parse(start_str)?;
        let end = DstRule::parse(end_str)?;
        Some(PosixTz { std_offset, dst: Some(PosixDst { dst_offset, start, end }) })
    }

    fn offset_at(&self, unix_secs: i64) -> i32 {
        let Some(ref dst) = self.dst else { return self.std_offset };
        let approx_days = unix_secs.saturating_add(i64::from(self.std_offset)).div_euclid(86_400);
        let (year, _, _) = civil_from_days(approx_days);
        let start_utc = dst.start.to_utc(year, self.std_offset);
        let end_utc = dst.end.to_utc(year, dst.dst_offset);
        let in_dst = if start_utc < end_utc {
            unix_secs >= start_utc && unix_secs < end_utc
        } else if start_utc > end_utc {
            unix_secs >= start_utc || unix_secs < end_utc
        } else {
            false
        };
        if in_dst { dst.dst_offset } else { self.std_offset }
    }
}

impl DstRule {
    fn parse(s: &str) -> Option<DstRule> {
        let (date_part, time_part) = match s.split_once('/') {
            Some((d, t)) => (d, Some(t)),
            None => (s, None),
        };
        let date = if let Some(rest) = date_part.strip_prefix('M') {
            let mut parts = rest.split('.');
            let month: u8 = parts.next()?.parse().ok()?;
            let week: u8 = parts.next()?.parse().ok()?;
            let weekday: u8 = parts.next()?.parse().ok()?;
            if parts.next().is_some() || !(1..=12).contains(&month) || !(1..=5).contains(&week) || weekday > 6 {
                return None;
            }
            DstDate::MonthWeekDay { month, week, weekday }
        } else if let Some(rest) = date_part.strip_prefix('J') {
            let day: u16 = rest.parse().ok()?;
            if !(1..=365).contains(&day) {
                return None;
            }
            DstDate::JulianNoLeap(day)
        } else {
            let day: u16 = date_part.parse().ok()?;
            if day > 365 {
                return None;
            }
            DstDate::JulianZero(day)
        };
        let time_secs = match time_part {
            Some(t) => {
                let (secs, tail) = parse_signed_hms(t, true)?;
                if !tail.is_empty() {
                    return None;
                }
                i64::from(secs)
            }
            None => 2 * 3_600,
        };
        Some(DstRule { date, time_secs })
    }

    fn to_utc(self, year: i32, active_offset_secs: i32) -> i64 {
        let day_count = match self.date {
            DstDate::MonthWeekDay { month, week, weekday: wd } => {
                let m = Month { year, month };
                let first_wd = m.first_weekday();
                let first_match = 1 + i32::from((wd + 7 - first_wd) % 7);
                let mut day = first_match + i32::from(week - 1) * 7;
                let max_day = i32::from(m.days());
                if day > max_day {
                    day -= 7;
                }
                days_from_civil(year, month, day)
            }
            DstDate::JulianNoLeap(j) => {
                let jan1 = days_from_civil(year, 1, 1);
                let is_leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
                let extra = i64::from(is_leap && j >= 60);
                jan1 + i64::from(j - 1) + extra
            }
            DstDate::JulianZero(n) => days_from_civil(year, 1, 1) + i64::from(n),
        };
        day_count.saturating_mul(86_400).saturating_add(self.time_secs).saturating_sub(i64::from(active_offset_secs))
    }
}

fn skip_tz_name(s: &str) -> Option<&str> {
    if let Some(rest) = s.strip_prefix('<') {
        let end = rest.find('>')?;
        if end == 0 {
            return None;
        }
        rest.get(end.checked_add(1)?..)
    } else {
        let n = s.bytes().take_while(|b| b.is_ascii_alphabetic()).count();
        if n == 0 {
            return None;
        }
        s.get(n..)
    }
}

fn parse_signed_hms(s: &str, extended_hours: bool) -> Option<(i32, &str)> {
    let (sign, rest) = if let Some(r) = s.strip_prefix('-') {
        (-1i32, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (1i32, r)
    } else {
        (1i32, s)
    };
    let (hours, rest) = take_u32(rest)?;
    let max_hours = if extended_hours { 167 } else { 24 };
    if hours > max_hours {
        return None;
    }
    let (mins, rest) = if let Some(r) = rest.strip_prefix(':') {
        let (m, r2) = take_u32(r)?;
        if m > 59 {
            return None;
        }
        (m, r2)
    } else {
        (0, rest)
    };
    let (secs, rest) = if let Some(r) = rest.strip_prefix(':') {
        let (sc, r2) = take_u32(r)?;
        if sc > 59 {
            return None;
        }
        (sc, r2)
    } else {
        (0, rest)
    };
    let total = (hours as i32).checked_mul(3_600)?.checked_add((mins as i32) * 60)?.checked_add(secs as i32)?;
    Some((sign.checked_mul(total)?, rest))
}

fn take_u32(s: &str) -> Option<(u32, &str)> {
    let n = s.bytes().take_while(|b| b.is_ascii_digit()).count();
    if n == 0 || n > 4 {
        return None;
    }
    let (digits, rest) = s.split_at_checked(n)?;
    Some((digits.parse().ok()?, rest))
}
