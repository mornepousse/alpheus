//! The tests of `sources/capture.rs`.

use crate::sources::capture::{read_all, read_source};
use crate::sources::limits::{LIST_DEADLINE, MAX_SOURCE_BYTES, MAX_SOURCE_LINES};
use crate::sources::source_entry::SourceEntry;
use alpheus_base::files::testing::TempDir;
use alpheus_common::exec::captured::Captured;
use alpheus_common::exec::captured::end::CaptureEnd;
use alpheus_common::exec::fake::FakeExecutor;
use alpheus_common::exec::system::SystemExecutor;
use alpheus_config::launcher::source_config::SourceConfig;
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::time::Instant;

/// An `sh` script in `dir`: a fake source's `list` (never a real menu).
fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
    p
}

/// The script runs as `sh <script>`, read rather than executed: a file just written can't be
/// exec'd while another test's fork still holds its write descriptor ("Text file busy").
fn source(name: &str, list: &Path) -> SourceConfig {
    SourceConfig {
        name: name.into(),
        list: alpheus_common::exec::argv::Argv::new(vec!["sh".into(), list.display().to_string()]).unwrap(),
        run: alpheus_common::exec::argv::Argv::fixed(&["fake-run", "{line}"]),
    }
}

/// The lines a real `sh` script gives, and what was logged.
fn read(s: &SourceConfig) -> (Vec<String>, Vec<String>) {
    let mut logged = Vec::new();
    let lines = read_source(s, &SystemExecutor::new(Duration::from_secs(5)), &mut |m| logged.push(m.to_string()));
    (lines, logged)
}

fn alive(pid: i32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat"))
        .is_ok_and(|st| st.rsplit_once(')').and_then(|(_, r)| r.trim_start().chars().next()) != Some('Z'))
}

fn pid_in(f: &Path) -> i32 {
    std::fs::read_to_string(f).unwrap().trim().parse().unwrap()
}

#[test]
fn a_source_s_lines_are_cleaned_and_deduplicated_in_order() {
    let d = TempDir::new("sources-clean");
    let body = r#"printf 'Captures \302\267 Zone\r\n'
printf 'Verrouiller\n\n   \n'
printf '\342\200\256Inverse\n'
printf 'Tab\there\001\n'
printf 'Verrouiller\n'
printf '\377bad\n'
printf '%0600d\n' 0
printf 'Derni\303\250re'"#;
    let (lines, logged) = read(&source("Outils", &script(&d, "fake-list", body)));
    assert_eq!(lines, ["Captures · Zone", "Verrouiller", "Inverse", "Tabhere", "Dernière"]);
    assert!(logged.is_empty(), "exit 0: nothing to say: {logged:?}");
}

#[test]
fn a_non_zero_exit_keeps_its_lines_and_is_logged_once_without_them() {
    let d = TempDir::new("sources-exit");
    let list = script(&d, "fake-list", "echo 'Captures · Zone'\necho bruit >&2\nexit 4");
    let (lines, logged) = read(&source("Outils", &list));
    assert_eq!(lines, ["Captures · Zone"], "stderr ignored, the lines kept");
    assert_eq!(logged, ["launcher source \"Outils\": exited with code 4, 1 lines kept"]);
}

#[test]
fn a_hang_is_killed_at_one_second_and_its_lines_so_far_are_kept() {
    let d = TempDir::new("sources-hang");
    let pid_file = d.join("child.pid");
    let body = format!("sleep 30 &\necho $! > '{}'\necho 'Lent · Une'\necho 'Lent · Deux'\nwait", pid_file.display());
    let t = Instant::now();
    let (lines, logged) = read(&source("Lent", &script(&d, "fake-list", &body)));
    let took = t.elapsed();
    assert!(took >= LIST_DEADLINE && took < Duration::from_millis(1800), "{took:?}");
    assert_eq!(lines, ["Lent · Une", "Lent · Deux"]);
    assert_eq!(logged, ["launcher source \"Lent\": timed out after 1 s, 2 lines kept"]);
    let pid = pid_in(&pid_file);
    let t = Instant::now();
    while alive(pid) {
        assert!(t.elapsed() < Duration::from_secs(2), "the source's child {pid} survived its kill");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_flood_stops_at_the_line_cap() {
    let d = TempDir::new("sources-flood");
    let list = script(&d, "fake-list", "i=0\nwhile :; do i=$((i+1)); echo \"Entrée $i\"; done");
    let (lines, logged) = read(&source("Déluge", &list));
    assert_eq!(lines.len(), MAX_SOURCE_LINES);
    assert_eq!((lines[0].as_str(), lines[MAX_SOURCE_LINES - 1].as_str()), ("Entrée 1", "Entrée 2000"));
    assert_eq!(logged, ["launcher source \"Déluge\": output cap reached (2000 lines or 256 KiB), 2000 lines kept"]);
}

#[test]
fn a_flood_of_long_lines_stops_at_the_byte_cap() {
    let d = TempDir::new("sources-bytes");
    let list = script(&d, "fake-list", "i=0\nwhile :; do i=$((i+1)); printf '%0399d\\n' \"$i\"; done");
    let (lines, logged) = read(&source("Gros", &list));
    assert_eq!(lines.len(), MAX_SOURCE_BYTES / 400, "whole 400-byte lines within 256 KiB; the cut one dropped");
    assert!(lines.iter().all(|l| l.len() == 399));
    assert_eq!(logged.len(), 1);
    assert!(logged[0].contains("output cap reached"), "{logged:?}");
}

#[test]
fn a_missing_program_is_logged_and_gives_nothing() {
    let absent = SourceConfig {
        name: "Absent".into(),
        list: alpheus_common::exec::argv::Argv::fixed(&["/nonexistent/alpheus-fake-list"]),
        run: alpheus_common::exec::argv::Argv::fixed(&["fake-run", "{line}"]),
    };
    let (lines, logged) = read(&absent);
    assert!(lines.is_empty());
    assert_eq!(logged, ["launcher source \"Absent\": program not found"]);
}

#[test]
fn read_all_numbers_entries_by_source_and_goes_on_after_a_failure() {
    let fake = FakeExecutor::new();
    let out = "Captures · Zone\nVerrouiller\n".as_bytes().to_vec();
    fake.capture_ok("fake-list", Captured { stdout: out, end: CaptureEnd::Exited(Some(0)) });
    let ok = SourceConfig {
        name: "Outils".into(),
        list: alpheus_common::exec::argv::Argv::fixed(&["fake-list"]),
        run: alpheus_common::exec::argv::Argv::fixed(&["fake-run", "{line}"]),
    };
    let gone = SourceConfig {
        name: "Absent".into(),
        list: alpheus_common::exec::argv::Argv::fixed(&["absent-list"]),
        run: alpheus_common::exec::argv::Argv::fixed(&["fake-run", "{line}"]),
    };
    let mut logged = Vec::new();
    let e = read_all(&[gone.clone(), ok.clone()], &fake, &mut |m| logged.push(m.to_string()));
    assert_eq!(e.sources, [gone, ok]);
    assert_eq!(e.items, [SourceEntry::new(1, "Captures · Zone"), SourceEntry::new(1, "Verrouiller")]);
    assert_eq!(e.items[0].path.as_deref(), Some("Captures"));
    assert_eq!(logged, ["launcher source \"Absent\": program not found"]);
    assert_eq!(fake.calls(), ["absent-list", "fake-list"], "in launcher.toml's order, one after another");
}
