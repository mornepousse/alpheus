//! Runtime placeholder expansion and row preview for launcher snippets (`snippets.toml`).
//!
//! Supported placeholders: `{date}`, `{time}`, `{datetime}`, `{uuid}`. Single-pass scanning so a
//! replacement value is never re-expanded, and any unknown `{…}` stays verbatim.

use alpheus_common::local_time::clock::LocalTime;
use std::fmt::Write as _;
use std::fs::File;
use std::io::Read as _;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static FALLBACK_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Expands `{date}`, `{time}`, `{datetime}` and `{uuid}` in `text` in a single pass.
///
/// Unknown `{…}` sequences stay literal; replacement text returned by `next_uuid` is never scanned.
pub fn expand(text: &str, now: LocalTime, mut next_uuid: impl FnMut() -> String) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(idx) = rest.find('{') {
        out.push_str(&rest[..idx]);
        rest = &rest[idx..];
        if let Some(after) = rest.strip_prefix("{date}") {
            let _ = write!(out, "{:04}-{:02}-{:02}", now.year, now.month, now.day);
            rest = after;
        } else if let Some(after) = rest.strip_prefix("{time}") {
            let _ = write!(out, "{:02}:{:02}", now.hour, now.minute);
            rest = after;
        } else if let Some(after) = rest.strip_prefix("{datetime}") {
            let _ = write!(out, "{:04}-{:02}-{:02} {:02}:{:02}", now.year, now.month, now.day, now.hour, now.minute);
            rest = after;
        } else if let Some(after) = rest.strip_prefix("{uuid}") {
            out.push_str(&next_uuid());
            rest = after;
        } else {
            out.push('{');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

/// Formats 16 bytes as a lowercase RFC 4122 version 4 UUID (`xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx`).
pub fn format_uuid_v4(mut bytes: [u8; 16]) -> String {
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let mut out = String::with_capacity(36);
    for (i, b) in bytes.iter().enumerate() {
        if matches!(i, 4 | 6 | 8 | 10) {
            out.push('-');
        }
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// Generates a random v4 UUID from `/dev/urandom`, falling back to a monotonic clock mix if the
/// kernel device cannot be read.
fn random_uuid_v4() -> String {
    let mut bytes = [0u8; 16];
    let ok = File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut bytes)).is_ok();
    if !ok {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
        let seq = FALLBACK_COUNTER.fetch_add(1, Ordering::Relaxed);
        let hi = (nanos as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ seq.rotate_left(17);
        let lo = ((nanos >> 64) as u64) ^ seq.wrapping_mul(0xbf58_476d_1ce4_e5b9);
        bytes[..8].copy_from_slice(&hi.to_le_bytes());
        bytes[8..].copy_from_slice(&lo.to_le_bytes());
    }
    format_uuid_v4(bytes)
}

/// Expands all placeholders using the current local clock and fresh v4 UUIDs.
pub fn expand_now(text: &str) -> String {
    let (now, _) = LocalTime::now();
    expand(text, now, random_uuid_v4)
}

/// Expands date/time placeholders for live preview in the launcher without reading `/dev/urandom`
/// or flickering `{uuid}` on every keystroke.
pub fn expand_preview(text: &str) -> String {
    let (now, _) = LocalTime::now();
    expand(text, now, || "{uuid}".to_string())
}

/// Single-line summary of a snippet's text for the launcher list row: the first non-empty line,
/// trimmed, tabs turned into spaces.
pub fn first_line_preview(text: &str) -> String {
    text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").replace('\t', " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_time() -> LocalTime {
        LocalTime { year: 2027, month: 3, day: 7, weekday: 0, hour: 9, minute: 5, second: 42 }
    }

    #[test]
    fn expands_all_placeholders_in_one_pass() {
        let mut n = 0u32;
        let out = expand("d={date} t={time} dt={datetime} u1={uuid} u2={uuid}", sample_time(), || {
            n += 1;
            format!("uuid-{n}")
        });
        assert_eq!(out, "d=2027-03-07 t=09:05 dt=2027-03-07 09:05 u1=uuid-1 u2=uuid-2");
    }

    #[test]
    fn keeps_unknown_braces_and_never_reexpands_replacements() {
        let out = expand("{unknown} {{date}} {uuid} {", sample_time(), || "{date}".into());
        assert_eq!(out, "{unknown} {2027-03-07} {date} {");
    }

    #[test]
    fn uuid_v4_sets_version_and_variant_bits() {
        let zeros = format_uuid_v4([0u8; 16]);
        assert_eq!(zeros, "00000000-0000-4000-8000-000000000000");

        let ones = format_uuid_v4([0xffu8; 16]);
        assert_eq!(ones, "ffffffff-ffff-4fff-bfff-ffffffffffff");
        assert_eq!(ones.len(), 36);
    }

    #[test]
    fn random_uuid_v4_produces_distinct_valid_uuids() {
        let a = random_uuid_v4();
        let b = random_uuid_v4();
        assert_eq!(a.len(), 36);
        assert_eq!(b.len(), 36);
        assert_ne!(a, b);
        assert_eq!(a.as_bytes()[14], b'4');
        assert!(matches!(a.as_bytes()[19], b'8' | b'9' | b'a' | b'b'));
    }

    #[test]
    fn first_line_preview_skips_blank_lines_and_flattens_tabs() {
        assert_eq!(first_line_preview("\n  \n\thello\tworld  \nsecond"), "hello world");
        assert_eq!(first_line_preview("   \n\t"), "");
    }
}
