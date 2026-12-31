//! Tests of world clock zone specs, TZif v1/v2/v3 parsing, POSIX TZ footers and day-delta display.

use crate::calendar::dates::days_from_civil;
use crate::calendar::zones::{LoadedZone, TzData, ZoneSpec, load_zone_from_roots, load_zones_from};
use std::path::PathBuf;

/// Builds a synthetic TZif v2 binary with given 64-bit transitions, ttinfo `(utoff, is_dst)` entries,
/// and optional POSIX TZ footer string.
fn build_tzif_v2(transitions: &[(i64, u8)], types: &[(i32, u8)], footer: Option<&str>) -> Vec<u8> {
    let mut out = Vec::new();
    // Minimal v1 header + body (0 transitions, 1 type = types[0]).
    out.extend_from_slice(b"TZif2");
    out.extend_from_slice(&[0u8; 15]);
    for v in [0u32, 0, 0, 0, 1, 1] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    out.extend_from_slice(&types[0].0.to_be_bytes());
    out.push(types[0].1);
    out.push(0);
    out.push(0); // 1 char abbrev

    // v2 header.
    out.extend_from_slice(b"TZif2");
    out.extend_from_slice(&[0u8; 15]);
    let timecnt = transitions.len() as u32;
    let typecnt = types.len() as u32;
    for v in [0u32, 0, 0, timecnt, typecnt, 1] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    for &(t, _) in transitions {
        out.extend_from_slice(&t.to_be_bytes());
    }
    for &(_, idx) in transitions {
        out.push(idx);
    }
    for &(off, dst) in types {
        out.extend_from_slice(&off.to_be_bytes());
        out.push(dst);
        out.push(0);
    }
    out.push(0); // 1 char abbrev
    out.push(b'\n');
    if let Some(f) = footer {
        out.extend_from_slice(f.as_bytes());
    }
    out.push(b'\n');
    out
}

fn utc_epoch(y: i32, m: u8, d: u8, h: u8, min: u8) -> i64 {
    days_from_civil(y, m, i32::from(d)) * 86_400 + i64::from(h) * 3_600 + i64::from(min) * 60
}

#[test]
fn zone_spec_parses_default_and_custom_labels_and_rejects_unsafe_names() {
    assert_eq!(ZoneSpec::parse("UTC"), Some(ZoneSpec { label: "UTC".into(), zone: "UTC".into() }));
    assert_eq!(ZoneSpec::parse("America/New_York"), Some(ZoneSpec { label: "New York".into(), zone: "America/New_York".into() }));
    assert_eq!(ZoneSpec::parse("NYC=America/New_York"), Some(ZoneSpec { label: "NYC".into(), zone: "America/New_York".into() }));
    assert_eq!(
        ZoneSpec::parse("America/Argentina/Buenos_Aires"),
        Some(ZoneSpec { label: "Buenos Aires".into(), zone: "America/Argentina/Buenos_Aires".into() })
    );
    for bad in ["", "/etc/passwd", "../UTC", "America/../UTC", "=UTC", "  =UTC", "America/New York"] {
        assert_eq!(ZoneSpec::parse(bad), None, "{bad:?}");
    }
}

#[test]
fn tzif_v2_resolves_transitions_and_posix_dst_footer() {
    // EST (-5h) and EDT (-4h), one explicit transition in 2020, then POSIX rule for later years.
    let t_2020 = utc_epoch(2020, 3, 8, 7, 0);
    let raw = build_tzif_v2(&[(t_2020, 1)], &[(-5 * 3_600, 0), (-4 * 3_600, 1)], Some("EST5EDT,M3.2.0,M11.1.0"));
    let tz = TzData::parse_tzif(&raw).unwrap();

    // Before first transition: standard offset (-5h).
    assert_eq!(tz.offset_at(utc_epoch(2019, 1, 1, 12, 0)), -5 * 3_600);
    // Summer 2026 (July 15): EDT (-4h) via POSIX footer.
    assert_eq!(tz.offset_at(utc_epoch(2026, 7, 15, 12, 0)), -4 * 3_600);
    // Winter 2026 (December 15): EST (-5h) via POSIX footer.
    assert_eq!(tz.offset_at(utc_epoch(2026, 12, 15, 12, 0)), -5 * 3_600);
    // Exact spring-forward boundary in 2026: 2nd Sunday of March = 2026-03-08 at 02:00 EST = 07:00 UTC.
    assert_eq!(tz.offset_at(utc_epoch(2026, 3, 8, 6, 59)), -5 * 3_600);
    assert_eq!(tz.offset_at(utc_epoch(2026, 3, 8, 7, 0)), -4 * 3_600);
    // Exact fall-back boundary in 2026: 1st Sunday of November = 2026-11-01 at 02:00 EDT = 06:00 UTC.
    assert_eq!(tz.offset_at(utc_epoch(2026, 11, 1, 5, 59)), -4 * 3_600);
    assert_eq!(tz.offset_at(utc_epoch(2026, 11, 1, 6, 0)), -5 * 3_600);
}

#[test]
fn posix_footer_handles_southern_hemisphere_and_angle_bracket_zones() {
    // Australia/Sydney: AEST-10AEDT,M10.1.0,M4.1.0/3 (DST from 1st Sun Oct to 1st Sun Apr).
    let sydney_raw = build_tzif_v2(&[], &[(10 * 3_600, 0)], Some("AEST-10AEDT,M10.1.0,M4.1.0/3"));
    let sydney = TzData::parse_tzif(&sydney_raw).unwrap();
    assert_eq!(sydney.offset_at(utc_epoch(2026, 1, 15, 0, 0)), 11 * 3_600, "January is summer DST");
    assert_eq!(sydney.offset_at(utc_epoch(2026, 7, 15, 0, 0)), 10 * 3_600, "July is winter standard");
    assert_eq!(sydney.offset_at(utc_epoch(2026, 12, 15, 0, 0)), 11 * 3_600, "December is summer DST");

    // Fixed angle-bracketed zone (e.g. Asia/Singapore <+08>-8 or half-hour IST-5:30).
    let sg_raw = build_tzif_v2(&[], &[(8 * 3_600, 0)], Some("<+08>-8"));
    let sg = TzData::parse_tzif(&sg_raw).unwrap();
    assert_eq!(sg.offset_at(utc_epoch(2026, 6, 1, 0, 0)), 8 * 3_600);

    let ist_raw = build_tzif_v2(&[], &[(5 * 3_600 + 1_800, 0)], Some("IST-5:30"));
    let ist = TzData::parse_tzif(&ist_raw).unwrap();
    assert_eq!(ist.offset_at(utc_epoch(2026, 6, 1, 0, 0)), 5 * 3_600 + 1_800);
}

#[test]
fn corrupt_or_truncated_tzif_is_rejected_without_panicking() {
    for bad in [&b""[..], b"TZif", b"NOPE2\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0", &[b'T'; 64]] {
        assert_eq!(TzData::parse_tzif(bad), None);
    }
}

#[test]
fn world_clock_computes_hour_minute_and_day_delta() {
    // 2026-10-05 20:15 UTC; local today is 2026-10-05.
    let now = utc_epoch(2026, 10, 5, 20, 15);
    let today = (2026, 10, 5);

    let utc = LoadedZone::new("UTC".into(), Some(TzData::utc())).resolve(now, today);
    assert_eq!(utc.time, Some((20, 15, 0)));

    let tokyo = LoadedZone::new("Tokyo".into(), Some(TzData::fixed(9 * 3_600))).resolve(now, today);
    assert_eq!(tokyo.time, Some((5, 15, 1)), "05:15 next day (+1d)");

    let hawaii = LoadedZone::new("Honolulu".into(), Some(TzData::fixed(-10 * 3_600))).resolve(utc_epoch(2026, 10, 5, 2, 0), today);
    assert_eq!(hawaii.time, Some((16, 0, -1)), "16:00 previous day (-1d)");

    let missing = LoadedZone::new("Mars".into(), None).resolve(now, today);
    assert_eq!(missing.time, None);
}

#[test]
fn load_zone_from_roots_reads_disk_tzif_and_handles_utc_without_disk() {
    let empty: Vec<PathBuf> = Vec::new();
    assert_eq!(load_zone_from_roots("UTC", &empty), Some(TzData::utc()));
    assert_eq!(load_zone_from_roots("../etc/passwd", &empty), None);

    let dir = std::env::temp_dir().join(format!("alpheus-tzif-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("Asia")).unwrap();
    let jst = build_tzif_v2(&[], &[(9 * 3_600, 0)], Some("JST-9"));
    std::fs::write(dir.join("Asia/Tokyo"), &jst).unwrap();

    let specs = vec!["UTC".to_string(), "JP=Asia/Tokyo".to_string(), "Mars/Olympus".to_string()];
    let loaded = load_zones_from(&specs, std::slice::from_ref(&dir));
    assert_eq!(loaded.len(), 3);
    let now = utc_epoch(2026, 10, 5, 10, 0);
    assert_eq!(loaded[0].resolve(now, (2026, 10, 5)).time, Some((10, 0, 0)));
    assert_eq!(loaded[1].label, "JP");
    assert_eq!(loaded[1].resolve(now, (2026, 10, 5)).time, Some((19, 0, 0)));
    assert_eq!(loaded[2].resolve(now, (2026, 10, 5)).time, None);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn local_to_utc_inverts_offset_across_dst() {
    let raw = build_tzif_v2(&[], &[(-5 * 3_600, 0), (-4 * 3_600, 1)], Some("EST5EDT,M3.2.0,M11.1.0"));
    let tz = TzData::parse_tzif(&raw).unwrap();
    // 2026-07-15 09:00 EDT = 13:00 UTC.
    assert_eq!(tz.local_to_utc(2026, 7, 15, 9, 0, 0), utc_epoch(2026, 7, 15, 13, 0));
    // 2026-12-15 09:00 EST = 14:00 UTC.
    assert_eq!(tz.local_to_utc(2026, 12, 15, 9, 0, 0), utc_epoch(2026, 12, 15, 14, 0));
}

/// Parses `bytes` and, when they are accepted, asks the zone for times at the edges of `i64`.
fn parse_and_query(bytes: &[u8]) -> Option<TzData> {
    let tz = TzData::parse_tzif(bytes);
    if let Some(tz) = &tz {
        for at in [i64::MIN, -1, 0, utc_epoch(2026, 7, 15, 12, 0), i64::MAX] {
            tz.offset_at(at);
            LoadedZone::new("x".into(), Some(tz.clone())).resolve(at, (2026, 7, 15));
        }
        tz.local_to_utc(9999, 12, 31, 23, 59, 59);
    }
    tz
}

#[test]
fn damaged_tzif_never_panics() {
    let types = [(-5 * 3_600, 0), (-4 * 3_600, 1)];
    let footers = ["EST5EDT,M3.2.0,M11.1.0", "<+08>-8<+09>,J60/-1,365/167"];
    for footer in footers {
        let sample = build_tzif_v2(&[(utc_epoch(2020, 3, 8, 7, 0), 1)], &types, Some(footer));
        let footer_start = sample.len() - footer.len() - 2;
        assert!(parse_and_query(&sample).is_some());

        for end in 0..sample.len() {
            let parsed = parse_and_query(&sample[..end]);
            assert!(end >= footer_start || parsed.is_none(), "a block cut at {end} was accepted");
        }
        for at in 0..sample.len() {
            for byte in [&[0x00][..], &[0xFF], "é".as_bytes()] {
                let mut bad = sample.clone();
                bad.splice(at..=at, byte.iter().copied());
                parse_and_query(&bad);
            }
        }
    }
}

#[test]
fn tzif_counts_claiming_huge_sizes_are_rejected() {
    let sample = build_tzif_v2(&[(0, 0)], &[(3_600, 0)], Some("CET-1"));
    let second_header = sample.windows(4).rposition(|w| w == b"TZif").unwrap();
    for header in [0, second_header] {
        for count in 0..6 {
            for huge in [u32::MAX, u32::MAX - 1, 1 << 31, 1 << 20] {
                let mut bad = sample.clone();
                let at = header + 20 + count * 4;
                bad[at..at + 4].copy_from_slice(&huge.to_be_bytes());
                assert_eq!(parse_and_query(&bad), None, "header at {header}, count {count} = {huge}");
            }
        }
    }
}
