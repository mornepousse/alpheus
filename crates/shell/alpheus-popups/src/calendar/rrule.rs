//! Minimal RFC 5545 `RRULE` parser and month-window recurrence expander, with no date crate.
//!
//! Only occurrences overlapping the visible month window are generated: an old recurring event
//! without `COUNT` jumps straight to the target window by arithmetic.
//!
//! Never:
//! - allocate or loop without a hard cap: malformed rules stop at `MAX_STEPS`;
//! - panic on extreme dates or out-of-range parameters.
//!
//! See: docs/features/calendar.md.

use crate::calendar::dates::{civil_from_days, days_from_civil, weekday};
use crate::calendar::month::Month;

/// Upper bound on recurrence periods walked for one rule in a single month query.
const MAX_STEPS: u32 = 4_096;

/// Upper bound on `INTERVAL` and `COUNT` so hostile input cannot overflow or spin.
const MAX_INTERVAL: u32 = 10_000;
const MAX_COUNT: u32 = 10_000;

/// Supported RFC 5545 recurrence frequencies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Freq {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

/// One `BYDAY` item, such as `MO`, `2TU` or `-1FR`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ByDay {
    /// Positive (1st..5th) or negative (-1 = last) occurrence within a month, or `None` for every.
    pub ordinal: Option<i8>,
    /// 0 = Sunday .. 6 = Saturday.
    pub weekday: u8,
}

/// Parsed subset of an RFC 5545 `RRULE` value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RRule {
    pub freq: Freq,
    pub interval: u32,
    pub count: Option<u32>,
    /// Inclusive UTC/local day limit from `UNTIL`.
    pub until_day: Option<i64>,
    pub by_day: Vec<ByDay>,
    pub by_month_day: Vec<i8>,
    pub by_month: Vec<u8>,
    /// Week start day (0 = Sunday .. 6 = Saturday); RFC 5545 default is Monday (1).
    pub wkst: u8,
}

impl RRule {
    /// Parses an `RRULE` value such as `"FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE,FR"`.
    pub fn parse(value: &str) -> Option<RRule> {
        let mut freq = None;
        let mut interval = 1u32;
        let mut count = None;
        let mut until_day = None;
        let mut by_day = Vec::new();
        let mut by_month_day = Vec::new();
        let mut by_month = Vec::new();
        let mut wkst = 1u8;

        for part in value.split(';') {
            let Some((k, v)) = part.split_once('=') else { continue };
            let key = k.trim();
            let val = v.trim();
            if key.eq_ignore_ascii_case("FREQ") {
                freq = parse_freq(val);
            } else if key.eq_ignore_ascii_case("INTERVAL") {
                if let Ok(n) = val.parse::<u32>() {
                    interval = n.clamp(1, MAX_INTERVAL);
                }
            } else if key.eq_ignore_ascii_case("COUNT") {
                if let Ok(n) = val.parse::<u32>() {
                    count = Some(n.min(MAX_COUNT));
                }
            } else if key.eq_ignore_ascii_case("UNTIL") {
                until_day = parse_until_day(val);
            } else if key.eq_ignore_ascii_case("BYDAY") {
                for tok in val.split(',') {
                    // Kept once: a repeated item would only multiply the expansion's work.
                    if let Some(bd) = parse_by_day(tok.trim())
                        && !by_day.contains(&bd)
                    {
                        by_day.push(bd);
                    }
                }
            } else if key.eq_ignore_ascii_case("BYMONTHDAY") {
                for tok in val.split(',') {
                    if let Ok(d) = tok.trim().parse::<i8>()
                        && d != 0
                        && (-31..=31).contains(&d)
                        && !by_month_day.contains(&d)
                    {
                        by_month_day.push(d);
                    }
                }
            } else if key.eq_ignore_ascii_case("BYMONTH") {
                for tok in val.split(',') {
                    if let Ok(m) = tok.trim().parse::<u8>()
                        && (1..=12).contains(&m)
                        && !by_month.contains(&m)
                    {
                        by_month.push(m);
                    }
                }
            } else if key.eq_ignore_ascii_case("WKST")
                && let Some(wd) = parse_weekday(val)
            {
                wkst = wd;
            }
        }

        by_month.sort_unstable();
        by_month.dedup();
        Some(RRule { freq: freq?, interval, count, until_day, by_day, by_month_day, by_month, wkst })
    }

    /// Start days of every occurrence whose span `[occ, occ + span_days - 1]` overlaps
    /// `[window_start, window_end]`, excluding any day in `exdates`.
    pub fn occurrences_in(&self, start_day: i64, span_days: i64, exdates: &[i64], window_start: i64, window_end: i64) -> Vec<i64> {
        let span = span_days.max(1);
        let eff_start = window_start.saturating_sub(span - 1);
        let eff_end = self.until_day.map_or(window_end, |u| window_end.min(u));
        if start_day > eff_end || eff_start > eff_end {
            return Vec::new();
        }
        let mut out = Vec::new();
        if let Some(max_count) = self.count {
            if max_count == 0 {
                return out;
            }
            let mut seen = 0u32;
            for k in 0..i64::from(MAX_STEPS) {
                let candidates = self.period_days(start_day, k);
                if self.period_min_day(start_day, k) > eff_end {
                    break;
                }
                for occ in candidates {
                    if occ < start_day {
                        continue;
                    }
                    if self.until_day.is_some_and(|u| occ > u) {
                        return out;
                    }
                    seen += 1;
                    if occ >= eff_start && occ <= eff_end && !exdates.contains(&occ) {
                        out.push(occ);
                    }
                    if seen >= max_count || occ > eff_end {
                        return out;
                    }
                }
            }
            return out;
        }

        let first_k = self.jump_period(start_day, eff_start);
        for step in 0..i64::from(MAX_STEPS) {
            let k = first_k + step;
            if self.period_min_day(start_day, k) > eff_end {
                break;
            }
            for occ in self.period_days(start_day, k) {
                if occ < start_day || occ < eff_start {
                    continue;
                }
                if occ > eff_end {
                    return out;
                }
                if !exdates.contains(&occ) {
                    out.push(occ);
                }
            }
        }
        out
    }

    /// Earliest period index `k >= 0` that can produce a day at or after `target`.
    fn jump_period(&self, start_day: i64, target: i64) -> i64 {
        if target <= start_day {
            return 0;
        }
        let iv = i64::from(self.interval);
        match self.freq {
            Freq::Daily => (target - start_day) / iv,
            Freq::Weekly => {
                let week0 = week_floor(start_day, self.wkst);
                ((target - week0) / (7 * iv)).max(0)
            }
            Freq::Monthly => {
                let (sy, sm, _) = civil_from_days(start_day);
                let (ty, tm, _) = civil_from_days(target);
                let diff = (i64::from(ty) - i64::from(sy)) * 12 + (i64::from(tm) - i64::from(sm));
                (diff / iv).max(0)
            }
            Freq::Yearly => {
                let (sy, _, _) = civil_from_days(start_day);
                let (ty, _, _) = civil_from_days(target);
                ((i64::from(ty) - i64::from(sy)) / iv).max(0)
            }
        }
    }

    /// Lower bound on any day that period `k` can produce (used to terminate the loop cleanly).
    fn period_min_day(&self, start_day: i64, k: i64) -> i64 {
        let iv = i64::from(self.interval);
        match self.freq {
            Freq::Daily => start_day.saturating_add(k.saturating_mul(iv)),
            Freq::Weekly => week_floor(start_day, self.wkst).saturating_add(k.saturating_mul(7 * iv)),
            Freq::Monthly => {
                let (sy, sm, _) = civil_from_days(start_day);
                let (y, m) = add_months(sy, sm, k.saturating_mul(iv));
                days_from_civil(y, m, 1)
            }
            Freq::Yearly => {
                let (sy, _, _) = civil_from_days(start_day);
                let y = i64::from(sy).saturating_add(k.saturating_mul(iv)).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
                days_from_civil(y, 1, 1)
            }
        }
    }

    /// Sorted occurrence days belonging to period `k`.
    fn period_days(&self, start_day: i64, k: i64) -> Vec<i64> {
        let iv = i64::from(self.interval);
        match self.freq {
            Freq::Daily => vec![start_day.saturating_add(k.saturating_mul(iv))],
            Freq::Weekly => {
                if self.by_day.is_empty() {
                    return vec![start_day.saturating_add(k.saturating_mul(7 * iv))];
                }
                let base = week_floor(start_day, self.wkst).saturating_add(k.saturating_mul(7 * iv));
                let mut days = Vec::with_capacity(7);
                for off in 0..7i64 {
                    let d = base.saturating_add(off);
                    let wd = weekday(d);
                    if self.by_day.iter().any(|b| b.weekday == wd) {
                        days.push(d);
                    }
                }
                days
            }
            Freq::Monthly => {
                let (sy, sm, sd) = civil_from_days(start_day);
                let (y, m) = add_months(sy, sm, k.saturating_mul(iv));
                self.month_candidates(y, m, sd)
            }
            Freq::Yearly => {
                let (sy, sm, sd) = civil_from_days(start_day);
                let y = i64::from(sy).saturating_add(k.saturating_mul(iv)).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
                let mut days = Vec::new();
                if self.by_month.is_empty() {
                    days.extend(self.month_candidates(y, sm, sd));
                } else {
                    for &m in &self.by_month {
                        days.extend(self.month_candidates(y, m, sd));
                    }
                    days.sort_unstable();
                    days.dedup();
                }
                days
            }
        }
    }

    fn month_candidates(&self, year: i32, month: u8, default_day: u8) -> Vec<i64> {
        let max_d = Month { year, month }.days();
        let mut out = Vec::new();
        if !self.by_day.is_empty() {
            for &bd in &self.by_day {
                let matching: Vec<u8> =
                    (1..=max_d).filter(|&d| weekday(days_from_civil(year, month, i32::from(d))) == bd.weekday).collect();
                match bd.ordinal {
                    None => {
                        for d in matching {
                            out.push(days_from_civil(year, month, i32::from(d)));
                        }
                    }
                    Some(ord) if ord > 0 => {
                        if let Some(&d) = matching.get(usize::from(ord.unsigned_abs() - 1)) {
                            out.push(days_from_civil(year, month, i32::from(d)));
                        }
                    }
                    Some(ord) => {
                        if let Some(idx) = matching.len().checked_sub(usize::from(ord.unsigned_abs()))
                            && let Some(&d) = matching.get(idx)
                        {
                            out.push(days_from_civil(year, month, i32::from(d)));
                        }
                    }
                }
            }
            out.sort_unstable();
            out.dedup();
        } else if !self.by_month_day.is_empty() {
            for &md in &self.by_month_day {
                let resolved = if md > 0 { i32::from(md) } else { i32::from(max_d) + i32::from(md) + 1 };
                if (1..=i32::from(max_d)).contains(&resolved) {
                    out.push(days_from_civil(year, month, resolved));
                }
            }
            out.sort_unstable();
            out.dedup();
        } else if default_day >= 1 && default_day <= max_d {
            out.push(days_from_civil(year, month, i32::from(default_day)));
        }
        out
    }
}

fn week_floor(day: i64, wkst: u8) -> i64 {
    let back = (weekday(day) + 7 - wkst % 7) % 7;
    day - i64::from(back)
}

fn add_months(year: i32, month: u8, delta: i64) -> (i32, u8) {
    let total = i64::from(year).saturating_mul(12).saturating_add(i64::from(month) - 1).saturating_add(delta);
    let y = total.div_euclid(12).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
    let m = total.rem_euclid(12) as u8 + 1;
    (y, m)
}

fn parse_freq(s: &str) -> Option<Freq> {
    if s.eq_ignore_ascii_case("DAILY") {
        Some(Freq::Daily)
    } else if s.eq_ignore_ascii_case("WEEKLY") {
        Some(Freq::Weekly)
    } else if s.eq_ignore_ascii_case("MONTHLY") {
        Some(Freq::Monthly)
    } else if s.eq_ignore_ascii_case("YEARLY") {
        Some(Freq::Yearly)
    } else {
        None
    }
}

fn parse_weekday(s: &str) -> Option<u8> {
    if s.eq_ignore_ascii_case("SU") {
        Some(0)
    } else if s.eq_ignore_ascii_case("MO") {
        Some(1)
    } else if s.eq_ignore_ascii_case("TU") {
        Some(2)
    } else if s.eq_ignore_ascii_case("WE") {
        Some(3)
    } else if s.eq_ignore_ascii_case("TH") {
        Some(4)
    } else if s.eq_ignore_ascii_case("FR") {
        Some(5)
    } else if s.eq_ignore_ascii_case("SA") {
        Some(6)
    } else {
        None
    }
}

fn parse_by_day(s: &str) -> Option<ByDay> {
    let (prefix, day) = s.split_at_checked(s.len().checked_sub(2)?)?;
    let wd = parse_weekday(day)?;
    let ordinal = if prefix.is_empty() {
        None
    } else {
        let n: i8 = prefix.parse().ok()?;
        if n == 0 || !(-5..=5).contains(&n) {
            return None;
        }
        Some(n)
    };
    Some(ByDay { ordinal, weekday: wd })
}

/// Extracts the YYYYMMDD date from an `UNTIL` value (`YYYYMMDD` or `YYYYMMDDTHHMMSS[Z]`).
fn parse_until_day(s: &str) -> Option<i64> {
    let bytes = s.as_bytes();
    if !bytes.get(..8)?.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let year: i32 = s.get(0..4)?.parse().ok()?;
    let month: u8 = s.get(4..6)?.parse().ok()?;
    let day: u8 = s.get(6..8)?.parse().ok()?;
    if !(1..=12).contains(&month) || day < 1 || day > (Month { year, month }).days() {
        return None;
    }
    Some(days_from_civil(year, month, i32::from(day)))
}
