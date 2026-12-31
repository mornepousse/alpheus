//! Local read-only iCalendar (`.ics`, RFC 5545) reader for the calendar popup.
//!
//! Files are read on popup open and dropped on close. Symlinks inside walked folders are not
//! followed, file size and total bytes are capped, and no path or event text is ever logged.
//!
//! Never:
//! - touch the network or start a thread or external command;
//! - write to any calendar file;
//! - log a path, summary or error text from a calendar file.
//!
//! See: docs/features/calendar.md, docs/configuration.md (`[clock] calendars`).

use crate::calendar::dates::days_from_civil;
use crate::calendar::month::Month;
use crate::calendar::rrule::RRule;
use crate::calendar::zones::{TzData, load_zone};
use alpheus_base::sys::clock::LocalTime;
use alpheus_base::text::clean;
use alpheus_common::files::read::open_regular;
use alpheus_config::modules::clock_config::MAX_CALENDARS;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Read as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

/// Maximum number of `.ics` files read per popup open (vdirsyncer stores one file per event).
const MAX_ICS_FILES: usize = 512;

/// Maximum size of one `.ics` file (1 MiB).
const MAX_ICS_FILE_BYTES: u64 = 1 << 20;

/// Maximum total bytes read across all `.ics` files in one popup open (4 MiB).
const MAX_ICS_TOTAL_BYTES: u64 = 4 << 20;

/// Maximum folder nesting below a configured `[clock] calendars` entry.
const MAX_WALK_DEPTH: usize = 4;

/// Maximum parsed `VEVENT` entries held while the calendar is open.
const MAX_EVENTS: usize = 2_048;

/// Maximum duration of one multi-day event in days.
const MAX_EVENT_SPAN_DAYS: i64 = 366;

/// One event displayed for a single day of the calendar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayEvent {
    /// Start time `(hour, minute)` in local time, or `None` for an all-day event (or a
    /// continuation day of a multi-day event).
    pub time: Option<(u8, u8)>,
    /// Cleaned, single-line summary.
    pub summary: String,
}

/// One parsed `VEVENT` kept in memory only while the popup is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawEvent {
    /// Start day as days since 1970-01-01.
    pub start_day: i64,
    /// Number of calendar days occupied (`>= 1`).
    pub span_days: i64,
    /// Local start `(hour, minute)` on the first day, or `None` for an all-day event.
    pub time: Option<(u8, u8)>,
    /// Cleaned single-line summary.
    pub summary: String,
    /// Optional recurrence rule.
    pub rrule: Option<RRule>,
    /// Excluded occurrence start days (`EXDATE`).
    pub exdates: Vec<i64>,
}

/// All events loaded for the current popup session.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Agenda {
    events: Vec<RawEvent>,
}

impl Agenda {
    /// Builds an agenda from already-parsed events (used by tests and callers).
    pub fn from_events(events: Vec<RawEvent>) -> Agenda {
        Agenda { events }
    }

    /// Expands all events overlapping `shown` into a map of `day (1..=31) -> sorted DayEvent list`.
    pub fn events_for_month(&self, shown: Month) -> BTreeMap<u8, Vec<DayEvent>> {
        let month = Month { year: shown.year, month: shown.month.clamp(1, 12) };
        let days_in_month = month.days();
        let win_start = days_from_civil(month.year, month.month, 1);
        let win_end = win_start + i64::from(days_in_month) - 1;
        let mut by_day: BTreeMap<u8, Vec<DayEvent>> = BTreeMap::new();

        for ev in &self.events {
            let span = ev.span_days.clamp(1, MAX_EVENT_SPAN_DAYS);
            let starts: Vec<i64> = if let Some(rule) = &ev.rrule {
                rule.occurrences_in(ev.start_day, span, &ev.exdates, win_start, win_end)
            } else {
                let ev_end = ev.start_day.saturating_add(span - 1);
                if ev.start_day <= win_end && ev_end >= win_start && !ev.exdates.contains(&ev.start_day) {
                    vec![ev.start_day]
                } else {
                    Vec::new()
                }
            };
            for occ_start in starts {
                let first = occ_start.max(win_start);
                let last = occ_start.saturating_add(span - 1).min(win_end);
                for day_idx in first..=last {
                    let dom = (day_idx - win_start + 1) as u8;
                    let time = if day_idx == occ_start { ev.time } else { None };
                    by_day.entry(dom).or_default().push(DayEvent { time, summary: ev.summary.clone() });
                }
            }
        }

        for list in by_day.values_mut() {
            list.sort_by(|a, b| a.time.cmp(&b.time).then_with(|| a.summary.cmp(&b.summary)));
            list.dedup();
        }
        by_day
    }
}

/// Loads local `.ics` files and directories listed in `[clock] calendars`.
pub fn load_calendars(paths: &[String]) -> Agenda {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let mut tz_cache: HashMap<String, Option<TzData>> = HashMap::new();
    let mut load_tz = |name: &str| -> Option<TzData> {
        if let Some(cached) = tz_cache.get(name) {
            return cached.clone();
        }
        let loaded = load_zone(name);
        tz_cache.insert(name.to_string(), loaded.clone());
        loaded
    };
    load_calendars_from(paths, home.as_deref(), &LocalTime::from_epoch, &mut load_tz)
}

/// Deterministic loader for tests: injects `home`, UTC-to-local conversion and TZ lookup.
pub fn load_calendars_from(
    paths: &[String],
    home: Option<&Path>,
    utc_to_local: &dyn Fn(i64) -> LocalTime,
    load_tz: &mut dyn FnMut(&str) -> Option<TzData>,
) -> Agenda {
    let mut budget = ReadBudget { files_read: 0, bytes_read: 0, visited_dirs: HashSet::new(), events: Vec::new() };
    for raw in paths.iter().take(MAX_CALENDARS) {
        if budget.exhausted() {
            break;
        }
        let Some(path) = expand_path(raw, home) else { continue };
        let Ok(meta) = std::fs::metadata(&path) else { continue };
        if meta.is_file() {
            read_ics_file(&path, &mut budget, utc_to_local, load_tz);
        } else if meta.is_dir() {
            budget.visited_dirs.insert((meta.dev(), meta.ino()));
            walk_dir(&path, 0, &mut budget, utc_to_local, load_tz);
        }
    }
    Agenda { events: budget.events }
}

/// Parses one `.ics` document using the system timezone and zoneinfo.
pub fn parse_ics(text: &str) -> Vec<RawEvent> {
    let mut tz_cache: HashMap<String, Option<TzData>> = HashMap::new();
    let mut load_tz = |name: &str| -> Option<TzData> {
        if let Some(cached) = tz_cache.get(name) {
            return cached.clone();
        }
        let loaded = load_zone(name);
        tz_cache.insert(name.to_string(), loaded.clone());
        loaded
    };
    parse_ics_with(text, &LocalTime::from_epoch, &mut load_tz)
}

/// Parses one `.ics` document with injected UTC-to-local conversion and TZ lookup.
pub fn parse_ics_with(
    text: &str,
    utc_to_local: &dyn Fn(i64) -> LocalTime,
    load_tz: &mut dyn FnMut(&str) -> Option<TzData>,
) -> Vec<RawEvent> {
    let mut out = Vec::new();
    parse_ics_into(text, &mut out, MAX_EVENTS, utc_to_local, load_tz);
    out
}

struct ReadBudget {
    files_read: usize,
    bytes_read: u64,
    visited_dirs: HashSet<(u64, u64)>,
    events: Vec<RawEvent>,
}

impl ReadBudget {
    fn exhausted(&self) -> bool {
        self.files_read >= MAX_ICS_FILES || self.bytes_read >= MAX_ICS_TOTAL_BYTES || self.events.len() >= MAX_EVENTS
    }
}

fn expand_path(raw: &str, home: Option<&Path>) -> Option<PathBuf> {
    if let Some(rest) = raw.strip_prefix("~/") {
        let h = home?;
        Some(h.join(rest))
    } else if raw.starts_with('/') {
        Some(PathBuf::from(raw))
    } else {
        None
    }
}

fn walk_dir(
    dir: &Path,
    depth: usize,
    budget: &mut ReadBudget,
    utc_to_local: &dyn Fn(i64) -> LocalTime,
    load_tz: &mut dyn FnMut(&str) -> Option<TzData>,
) {
    if depth >= MAX_WALK_DEPTH || budget.exhausted() {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();

    for path in entries {
        if budget.exhausted() {
            break;
        }
        let Ok(sym) = std::fs::symlink_metadata(&path) else { continue };
        if sym.file_type().is_symlink() {
            continue;
        }
        if sym.is_dir() {
            if budget.visited_dirs.insert((sym.dev(), sym.ino())) {
                walk_dir(&path, depth + 1, budget, utc_to_local, load_tz);
            }
        } else if sym.is_file() && has_ics_extension(&path) {
            read_ics_file(&path, budget, utc_to_local, load_tz);
        }
    }
}

fn has_ics_extension(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("ics"))
}

fn read_ics_file(
    path: &Path,
    budget: &mut ReadBudget,
    utc_to_local: &dyn Fn(i64) -> LocalTime,
    load_tz: &mut dyn FnMut(&str) -> Option<TzData>,
) {
    if budget.exhausted() {
        return;
    }
    let Ok(file) = open_regular(path) else { return };
    let remaining = MAX_ICS_TOTAL_BYTES.saturating_sub(budget.bytes_read);
    let cap = MAX_ICS_FILE_BYTES.min(remaining);
    let mut buf = Vec::new();
    if file.take(cap + 1).read_to_end(&mut buf).is_err() {
        return;
    }
    if buf.len() as u64 > cap {
        return;
    }
    budget.files_read += 1;
    budget.bytes_read = budget.bytes_read.saturating_add(buf.len() as u64);
    let Ok(text) = std::str::from_utf8(&buf) else { return };
    let limit = MAX_EVENTS.saturating_sub(budget.events.len());
    parse_ics_into(text, &mut budget.events, limit, utc_to_local, load_tz);
}

#[derive(Default)]
struct EventBuilder {
    dtstart: Option<IcsTime>,
    dtend: Option<IcsTime>,
    duration_secs: Option<i64>,
    summary: Option<String>,
    rrule: Option<RRule>,
    exdates: Vec<i64>,
    cancelled: bool,
}

#[derive(Clone, Copy)]
struct IcsTime {
    day: i64,
    time: Option<(u8, u8)>,
}

fn parse_ics_into(
    text: &str,
    out: &mut Vec<RawEvent>,
    max_add: usize,
    utc_to_local: &dyn Fn(i64) -> LocalTime,
    load_tz: &mut dyn FnMut(&str) -> Option<TzData>,
) {
    let lines = unfold_lines(text);
    let mut in_vevent = false;
    let mut nested_depth = 0u32;
    let mut builder = EventBuilder::default();
    let mut added = 0usize;

    for line in &lines {
        if added >= max_add {
            break;
        }
        let Some((head, val)) = line.split_once(':') else { continue };
        let (prop_name, params) = split_prop_head(head);
        let value = val.trim();

        if prop_name.eq_ignore_ascii_case("BEGIN") {
            if in_vevent {
                nested_depth = nested_depth.saturating_add(1);
            } else if value.eq_ignore_ascii_case("VEVENT") {
                in_vevent = true;
                nested_depth = 0;
                builder = EventBuilder::default();
            }
            continue;
        }
        if prop_name.eq_ignore_ascii_case("END") {
            if in_vevent {
                if nested_depth > 0 {
                    nested_depth -= 1;
                } else if value.eq_ignore_ascii_case("VEVENT") {
                    in_vevent = false;
                    if let Some(ev) = finish_event(builder) {
                        out.push(ev);
                        added += 1;
                    }
                    builder = EventBuilder::default();
                }
            }
            continue;
        }

        if !in_vevent || nested_depth > 0 {
            continue;
        }

        if prop_name.eq_ignore_ascii_case("STATUS") {
            if value.eq_ignore_ascii_case("CANCELLED") {
                builder.cancelled = true;
            }
        } else if prop_name.eq_ignore_ascii_case("SUMMARY") {
            builder.summary = Some(unescape_ics_text(value));
        } else if prop_name.eq_ignore_ascii_case("DTSTART") {
            builder.dtstart = parse_ics_time(value, params, utc_to_local, load_tz);
        } else if prop_name.eq_ignore_ascii_case("DTEND") {
            builder.dtend = parse_ics_time(value, params, utc_to_local, load_tz);
        } else if prop_name.eq_ignore_ascii_case("DURATION") {
            builder.duration_secs = parse_duration_secs(value);
        } else if prop_name.eq_ignore_ascii_case("RRULE") {
            builder.rrule = RRule::parse(value);
        } else if prop_name.eq_ignore_ascii_case("EXDATE") {
            for item in value.split(',') {
                if let Some(t) = parse_ics_time(item.trim(), params, utc_to_local, load_tz) {
                    builder.exdates.push(t.day);
                }
            }
        }
    }
}

fn finish_event(b: EventBuilder) -> Option<RawEvent> {
    if b.cancelled {
        return None;
    }
    let start = b.dtstart?;
    let span_days = compute_span_days(start, b.dtend, b.duration_secs);
    let raw_summary = b.summary.unwrap_or_default();
    let cleaned = clean(&raw_summary);
    let trimmed = cleaned.trim();
    let summary = if trimmed.is_empty() { "(untitled)".to_string() } else { trimmed.to_string() };
    Some(RawEvent { start_day: start.day, span_days, time: start.time, summary, rrule: b.rrule, exdates: b.exdates })
}

fn compute_span_days(start: IcsTime, end: Option<IcsTime>, duration_secs: Option<i64>) -> i64 {
    if let Some(end) = end {
        let diff = end.day - start.day;
        if diff <= 0 {
            return 1;
        }
        // An all-day DTEND is exclusive; a timed DTEND at 00:00 also ends cleanly before that day.
        let exclusive = start.time.is_none() || end.time.is_none() || end.time == Some((0, 0));
        let span = if exclusive { diff } else { diff + 1 };
        return span.clamp(1, MAX_EVENT_SPAN_DAYS);
    }
    if let Some(dur) = duration_secs
        && dur > 0
    {
        if let Some((h, m)) = start.time {
            let start_of_day_secs = i64::from(h) * 3_600 + i64::from(m) * 60;
            let end_offset = start_of_day_secs.saturating_add(dur);
            let extra_days = end_offset.div_euclid(86_400);
            let end_rem = end_offset.rem_euclid(86_400);
            let span = if extra_days <= 0 {
                1
            } else if end_rem == 0 {
                extra_days
            } else {
                extra_days + 1
            };
            return span.clamp(1, MAX_EVENT_SPAN_DAYS);
        }
        let days = (dur - 1) / 86_400 + 1;
        return days.clamp(1, MAX_EVENT_SPAN_DAYS);
    }
    1
}

/// RFC 5545 §3.1 line unfolding: joins continuation lines starting with a single space or tab.
fn unfold_lines(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in text.lines() {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if let Some(rest) = line.strip_prefix(' ').or_else(|| line.strip_prefix('\t')) {
            if let Some(last) = out.last_mut() {
                last.push_str(rest);
            }
        } else if !line.is_empty() {
            out.push(line.to_string());
        }
    }
    out
}

fn split_prop_head(head: &str) -> (&str, &str) {
    match head.split_once(';') {
        Some((name, params)) => (name.trim(), params),
        None => (head.trim(), ""),
    }
}

fn find_param<'a>(params: &'a str, wanted: &str) -> Option<&'a str> {
    for part in params.split(';') {
        let Some((k, v)) = part.split_once('=') else { continue };
        if k.trim().eq_ignore_ascii_case(wanted) {
            let trimmed = v.trim();
            return Some(trimmed.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(trimmed));
        }
    }
    None
}

fn parse_ics_time(
    val: &str,
    params: &str,
    utc_to_local: &dyn Fn(i64) -> LocalTime,
    load_tz: &mut dyn FnMut(&str) -> Option<TzData>,
) -> Option<IcsTime> {
    let value_is_date = find_param(params, "VALUE").is_some_and(|v| v.eq_ignore_ascii_case("DATE"));
    let bytes = val.as_bytes();
    if !bytes.get(..8)?.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let year: i32 = val.get(0..4)?.parse().ok()?;
    let month: u8 = val.get(4..6)?.parse().ok()?;
    let day: u8 = val.get(6..8)?.parse().ok()?;
    if !(1..=12).contains(&month) || day < 1 || day > (Month { year, month }).days() {
        return None;
    }
    if value_is_date || bytes.len() == 8 {
        return Some(IcsTime { day: days_from_civil(year, month, i32::from(day)), time: None });
    }
    if bytes.get(8) != Some(&b'T') || !bytes.get(9..15)?.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let hour: u8 = val.get(9..11)?.parse().ok()?;
    let minute: u8 = val.get(11..13)?.parse().ok()?;
    let second: u8 = val.get(13..15)?.parse().ok()?;
    if hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    let sec = second.min(59);
    if bytes.get(15) == Some(&b'Z') {
        let epoch = days_from_civil(year, month, i32::from(day))
            .saturating_mul(86_400)
            .saturating_add(i64::from(hour) * 3_600 + i64::from(minute) * 60 + i64::from(sec));
        let local = utc_to_local(epoch);
        return Some(IcsTime {
            day: days_from_civil(local.year, local.month, i32::from(local.day)),
            time: Some((local.hour, local.minute)),
        });
    }
    if let Some(tzid) = find_param(params, "TZID")
        && let Some(tz) = load_tz(tzid)
    {
        let epoch = tz.local_to_utc(year, month, day, hour, minute, sec);
        let local = utc_to_local(epoch);
        return Some(IcsTime {
            day: days_from_civil(local.year, local.month, i32::from(local.day)),
            time: Some((local.hour, local.minute)),
        });
    }
    Some(IcsTime { day: days_from_civil(year, month, i32::from(day)), time: Some((hour, minute)) })
}

/// Parses an RFC 5545 positive `DURATION` (`P2D`, `P1W`, `PT1H30M`, `P1DT2H`). Negative or zero
/// durations return `None`.
fn parse_duration_secs(s: &str) -> Option<i64> {
    let rest = s.strip_prefix('+').unwrap_or(s);
    if rest.starts_with('-') {
        return None;
    }
    let rest = rest.strip_prefix('P')?;
    let mut total = 0i64;
    let mut num: Option<i64> = None;
    let mut in_time = false;
    for b in rest.bytes() {
        if b.is_ascii_digit() {
            let d = i64::from(b - b'0');
            num = Some(num.unwrap_or(0).saturating_mul(10).saturating_add(d));
        } else if b == b'T' {
            in_time = true;
        } else {
            let n = num.take()?;
            let unit = match (in_time, b) {
                (false, b'W') => 7 * 86_400,
                (false, b'D') => 86_400,
                (true, b'H') => 3_600,
                (true, b'M') => 60,
                (true, b'S') => 1,
                _ => return None,
            };
            total = total.saturating_add(n.saturating_mul(unit));
        }
    }
    (total > 0).then_some(total)
}

/// Unescapes RFC 5545 text sequences (`\n`, `\N`, `\,`, `\;`, `\\`).
fn unescape_ics_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n' | 'N') => out.push(' '),
                Some(esc @ (',' | ';' | '\\')) => out.push(esc),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}
