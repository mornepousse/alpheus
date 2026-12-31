//! Tests of the local read-only `.ics` reader: folding, nested `VALARM`, multi-day spans, UTC and
//! `TZID` conversion, `STATUS:CANCELLED`, `EXDATE`, `RRULE` and bounded directory walking.

use crate::calendar::dates::civil_from_days;
use crate::calendar::ics::{Agenda, DayEvent, load_calendars_from, parse_ics_with};
use crate::calendar::month::Month;
use crate::calendar::zones::TzData;
use alpheus_base::sys::clock::LocalTime;

/// Deterministic local timezone (+02:00, e.g. CEST) for tests.
fn plus_two(epoch: i64) -> LocalTime {
    let shifted = epoch + 2 * 3_600;
    let days = shifted.div_euclid(86_400);
    let rem = shifted.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    LocalTime {
        year,
        month,
        day,
        weekday: ((days + 4).rem_euclid(7)) as u8,
        hour: (rem / 3_600) as u8,
        minute: ((rem % 3_600) / 60) as u8,
        second: (rem % 60) as u8,
    }
}

fn oct_month() -> Month {
    Month { year: 2026, month: 10 }
}

#[test]
fn parses_all_day_timed_utc_tzid_folded_and_ignores_valarm_and_cancelled() {
    let ics = concat!(
        "BEGIN:VCALENDAR\r\n",
        "VERSION:2.0\r\n",
        "BEGIN:VEVENT\r\n",
        "DTSTART;VALUE=DATE:20261005\r\n",
        "DTEND;VALUE=DATE:20261006\r\n",
        "SUMMARY:All-day\\, folded\r\n",
        "  event\\nline\r\n",
        "BEGIN:VALARM\r\n",
        "ACTION:DISPLAY\r\n",
        "SUMMARY:Alarm text must not overwrite\r\n",
        "TRIGGER:-PT15M\r\n",
        "END:VALARM\r\n",
        "END:VEVENT\r\n",
        "BEGIN:VEVENT\r\n",
        "DTSTART:20261005T073000Z\r\n",
        "DTEND:20261005T083000Z\r\n",
        "SUMMARY:UTC standup\r\n",
        "END:VEVENT\r\n",
        "BEGIN:VEVENT\r\n",
        "DTSTART;TZID=\"America/New_York\":20261005T090000\r\n",
        "DURATION:PT1H\r\n",
        "SUMMARY:New York call\r\n",
        "END:VEVENT\r\n",
        "BEGIN:VEVENT\r\n",
        "DTSTART:20261005T110000\r\n",
        "STATUS:CANCELLED\r\n",
        "SUMMARY:Cancelled meeting\r\n",
        "END:VEVENT\r\n",
        "END:VCALENDAR\r\n",
    );

    let mut tz = |name: &str| if name == "America/New_York" { Some(TzData::fixed(-4 * 3_600)) } else { None };
    let agenda = Agenda::from_events(parse_ics_with(ics, &plus_two, &mut tz));
    let by_day = agenda.events_for_month(oct_month());
    let oct5 = &by_day[&5];
    assert_eq!(
        oct5,
        &[
            DayEvent { time: None, summary: "All-day, folded event line".into() },
            DayEvent { time: Some((9, 30)), summary: "UTC standup".into() },
            DayEvent { time: Some((15, 0)), summary: "New York call".into() },
        ],
        "all-day first, then sorted local times; VALARM and CANCELLED ignored"
    );
    assert!(!by_day.contains_key(&6), "all-day DTEND is exclusive");
}

#[test]
fn multi_day_events_span_each_day_and_midnight_end_does_not_spill() {
    let ics = "\
BEGIN:VCALENDAR\n\
BEGIN:VEVENT\n\
DTSTART;VALUE=DATE:20261010\n\
DTEND;VALUE=DATE:20261013\n\
SUMMARY:Conference\n\
END:VEVENT\n\
BEGIN:VEVENT\n\
DTSTART:20261020T220000\n\
DTEND:20261021T000000\n\
SUMMARY:Late talk\n\
END:VEVENT\n\
END:VCALENDAR\n";

    let mut no_tz = |_: &str| None;
    let by_day = Agenda::from_events(parse_ics_with(ics, &plus_two, &mut no_tz)).events_for_month(oct_month());
    for d in [10, 11, 12] {
        assert_eq!(by_day[&d], [DayEvent { time: None, summary: "Conference".into() }]);
    }
    assert!(!by_day.contains_key(&13));
    assert_eq!(by_day[&20], [DayEvent { time: Some((22, 0)), summary: "Late talk".into() }]);
    assert!(!by_day.contains_key(&21), "00:00 DTEND ends cleanly before the next day");
}

#[test]
fn directory_loader_expands_tilde_reads_nested_ics_and_skips_symlinks_and_non_ics() {
    let root = std::env::temp_dir().join(format!("alpheus-ics-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let sub = root.join("calendars/personal");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::write(
        sub.join("one.ics"),
        "BEGIN:VCALENDAR\nBEGIN:VEVENT\nDTSTART:20261015T100000\nSUMMARY:Dentist\nEND:VEVENT\nEND:VCALENDAR\n",
    )
    .unwrap();
    std::fs::write(sub.join("notes.txt"), "BEGIN:VEVENT\nDTSTART:20261015T110000\nSUMMARY:Ignored\nEND:VEVENT\n").unwrap();
    // Symlink inside the walked directory is skipped.
    let outside = root.join("outside.ics");
    std::fs::write(&outside, "BEGIN:VCALENDAR\nBEGIN:VEVENT\nDTSTART:20261015T120000\nSUMMARY:Symlinked\nEND:VEVENT\nEND:VCALENDAR\n")
        .unwrap();
    let _ = std::os::unix::fs::symlink(&outside, sub.join("link.ics"));

    let mut no_tz = |_: &str| None;
    let paths = vec!["~/calendars".to_string(), "/nonexistent/calendar/path".to_string()];
    let agenda = load_calendars_from(&paths, Some(&root), &plus_two, &mut no_tz);
    let by_day = agenda.events_for_month(oct_month());
    assert_eq!(by_day[&15], [DayEvent { time: Some((10, 0)), summary: "Dentist".into() }]);

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn damaged_ics_never_panics() {
    let ics = concat!(
        "BEGIN:VCALENDAR\r\n",
        "BEGIN:VEVENT\r\n",
        "DTSTART;TZID=\"Test/Zone\":20261005T090000\r\n",
        "DURATION:P1DT2H30M\r\n",
        "RRULE:FREQ=MONTHLY;BYDAY=-1FR;UNTIL=20271231T000000Z\r\n",
        "EXDATE;VALUE=DATE:20261030,20261127\r\n",
        "SUMMARY:Sample\\, text\r\n",
        " folded\r\n",
        "END:VEVENT\r\n",
        "BEGIN:VEVENT\r\n",
        "DTSTART:99991231T235960Z\r\n",
        "DTEND:00000101T000000Z\r\n",
        "DURATION:P99999999999999999999W\r\n",
        "END:VEVENT\r\n",
        "END:VCALENDAR\r\n",
    );
    let parse = |text: &str| {
        let mut tz = |_: &str| Some(TzData::fixed(3_600));
        let events = parse_ics_with(text, &plus_two, &mut tz);
        let count = events.len();
        let agenda = Agenda::from_events(events);
        for month in [oct_month(), Month { year: 9999, month: 12 }, Month { year: 0, month: 1 }] {
            agenda.events_for_month(month);
        }
        count
    };
    let full = parse(ics);
    assert_eq!(full, 2);
    let first_end = ics.find("END:VEVENT").unwrap() + "END:VEVENT".len();

    for end in 0..ics.len() {
        let count = parse(&ics[..end]);
        assert!(count <= full);
        assert!(end >= first_end || count == 0, "an unfinished event was kept at {end}");
    }
    for at in 0..ics.len() {
        for byte in [&[0x00][..], &[0xFF], "é".as_bytes()] {
            let mut bad = ics.as_bytes().to_vec();
            bad.splice(at..=at, byte.iter().copied());
            assert!(parse(&String::from_utf8_lossy(&bad)) <= full);
        }
    }
}
