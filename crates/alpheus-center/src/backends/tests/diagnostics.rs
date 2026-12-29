//! Tests of the diagnostics through systemd's tools: the exact commands, the limits, the report, the poke.

use crate::backends::diagnostics::check_result::CheckResult;
use crate::backends::diagnostics::no_poke::NoPoke;
use crate::backends::diagnostics::poke::DaemonPoke;
use crate::backends::diagnostics::poke_answer::PokeAnswer;
use crate::backends::diagnostics::socket_poke::SocketPoke;
use crate::backends::diagnostics::systemd::*;
use crate::backends::diagnostics::unit_action::UnitAction;
use crate::backends::diagnostics::*;
use crate::config::check::Check;
use crate::diagnostics::query::scope::Scope;
use crate::diagnostics::query::{JournalQuery, journal_args};
use crate::diagnostics::report::host::HostFacts;
use alpheus_common::backends::error::BackendError;
use alpheus_common::diagnostics::query::preset::Preset;
use alpheus_common::exec::captured::Captured;
use alpheus_common::exec::captured::end::CaptureEnd;
use alpheus_common::exec::captured::limits::CaptureLimits;
use alpheus_common::exec::error::ExecError;
use alpheus_common::exec::executor::MAX_INPUT;
use alpheus_common::exec::fake::FakeExecutor;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use std::sync::Arc;
use std::time::Duration;

const FAILED: &str = include_str!("../../../tests/fixtures/diag-failed-system.json");
const SHOW: &str = include_str!("../../../tests/fixtures/diag-show-restarts.txt");
const JOURNAL: &str = include_str!("../../../tests/fixtures/diag-journal.jsonl");

fn done(stdout: &str) -> Captured {
    Captured { stdout: stdout.as_bytes().to_vec(), end: CaptureEnd::Exited(Some(0)) }
}

fn tools() -> (Arc<FakeExecutor>, SystemdTools) {
    let f = Arc::new(FakeExecutor::new());
    (f.clone(), SystemdTools::new(f))
}

#[test]
fn failed_reads_both_managers() {
    let (f, t) = tools();
    f.capture_ok("systemctl list-units --failed --output=json --no-pager", done(FAILED));
    f.capture_ok("systemctl --user list-units --failed --output=json --no-pager", done("[]"));
    assert_eq!(t.failed(Scope::System).unwrap().len(), 3);
    assert_eq!(t.failed(Scope::User), Ok(vec![]));
    assert!(f.limits().iter().all(|(_, l)| *l == SMALL), "3 s, 256 KiB, 2,000 lines");
    f.capture_ok("systemctl list-units --failed --output=json --no-pager", done("nope"));
    assert!(matches!(t.failed(Scope::System), Err(BackendError::Unparsable { .. })));
}

#[test]
fn restarts_and_the_picker() {
    let (f, t) = tools();
    f.capture_ok("systemctl show --property=Id,NRestarts,ActiveState,SubState --no-pager *.service", done(SHOW));
    assert_eq!(t.restarts(Scope::System, 3).unwrap()[0].unit, "example-sync.service");
    assert_eq!(f.limits()[0].1, SHOW_LIMITS_FOR_TEST);
    f.capture_ok(
        "systemctl --user list-units --type=service --all --output=json --no-pager",
        done(r#"[{"unit":"z.service","load":"loaded"},{"unit":"a.service","load":"loaded"},{"unit":"gone.service","load":"not-found"}]"#),
    );
    assert_eq!(t.service_units(Scope::User).unwrap(), ["a.service", "z.service"], "loaded only, sorted");
    let many: Vec<String> = (0..600).map(|i| format!(r#"{{"unit":"u{i:04}.service","load":"loaded"}}"#)).collect();
    f.capture_ok("systemctl list-units --type=service --all --output=json --no-pager", done(&format!("[{}]", many.join(","))));
    assert_eq!(t.service_units(Scope::System).unwrap().len(), 512);
}

const SHOW_LIMITS_FOR_TEST: CaptureLimits = CaptureLimits { deadline: Duration::from_secs(3), max_bytes: 512 << 10, max_lines: 20_000 };

#[test]
fn no_coredump_is_an_empty_list() {
    let (f, t) = tools();
    let line = "coredumpctl list --json=short --no-pager --reverse --since=-7d -n 20";
    f.capture_ok(line, Captured { stdout: vec![], end: CaptureEnd::Exited(Some(1)) });
    assert_eq!(t.crashes(), Ok(vec![]));
    f.capture_ok(line, Captured { stdout: b"boom".to_vec(), end: CaptureEnd::Exited(Some(1)) });
    assert!(matches!(t.crashes(), Err(BackendError::Failed { code: Some(1), .. })), "exit 1 with output is a failure");
    f.capture_ok(line, done(include_str!("../../../tests/fixtures/diag-coredumps.json")));
    assert_eq!(t.crashes().unwrap().len(), 3);
}

#[test]
fn a_missing_tool_is_missing_and_a_cut_read_is_an_error() {
    let (f, t) = tools();
    assert_eq!(t.crashes(), Err(BackendError::Missing { tool: "coredumpctl".into() }));
    assert_eq!(t.boot_time(), Err(BackendError::Missing { tool: "systemd-analyze".into() }));
    f.capture_ok("systemctl list-units --failed --output=json --no-pager", Captured { stdout: b"[{".to_vec(), end: CaptureEnd::TimedOut });
    assert_eq!(t.failed(Scope::System), Err(BackendError::Timeout { tool: "systemctl".into() }));
    f.capture_ok(
        "systemctl --user list-units --failed --output=json --no-pager",
        Captured { stdout: b"[{".to_vec(), end: CaptureEnd::Capped },
    );
    assert!(matches!(t.failed(Scope::User), Err(BackendError::Unparsable { .. })));
}

#[test]
fn boot_report_reads() {
    let (f, t) = tools();
    f.capture_ok(
        "systemd-analyze time --no-pager",
        done("\nStartup finished in 3.2s (firmware) + 8.1s (userspace) = 21.3s\ngraphical.target reached after 7.9s\n"),
    );
    assert_eq!(t.boot_time().unwrap(), "Startup finished in 3.2s (firmware) + 8.1s (userspace) = 21.3s");
    f.capture_ok("systemd-analyze blame --no-pager", done(include_str!("../../../tests/fixtures/diag-blame.txt")));
    assert_eq!(t.blame(2).unwrap().len(), 2);
    f.capture_ok(
        "systemd-analyze critical-chain --no-pager",
        done(
            "The time when unit became active is printed after the \"@\" character.\n\ngraphical.target @7.9s\n└─multi-user.target @7.9s\n",
        ),
    );
    assert_eq!(t.critical_chain(2).unwrap().len(), 2, "empty lines skipped, bounded");
    assert!(
        f.limits().iter().filter(|(l, _)| l.contains("blame") || l.contains("critical")).all(|(_, l)| l.deadline == Duration::from_secs(5))
    );
}

#[test]
fn session_env_keeps_only_the_names_asked() {
    let (f, t) = tools();
    f.capture_ok("systemctl --user show-environment", done(include_str!("../../../tests/fixtures/diag-show-environment.txt")));
    let vars = t.session_env(&["WAYLAND_DISPLAY"]).unwrap();
    assert_eq!(vars, [("WAYLAND_DISPLAY".to_string(), "wayland-1".to_string())]);
    f.capture_ok("systemctl --version", done("systemd 260 (260.5)\n+PAM +AUDIT\n"));
    assert_eq!(t.systemd_version().unwrap(), "systemd 260 (260.5)");
}

#[test]
fn the_journal_reads_with_its_bounds() {
    let (f, t) = tools();
    let q = JournalQuery::new(Preset::Live, 500);
    let line = format!("journalctl {}", journal_args(&q).unwrap().join(" "));
    f.capture_ok(&line, done(JOURNAL));
    let read = t.journal(&q).unwrap();
    assert_eq!(read.entries.len(), 3);
    assert!(!read.capped && !read.timed_out);
    let (_, l) = &f.limits()[0];
    assert_eq!((l.deadline, l.max_bytes, l.max_lines), (Duration::from_secs(5), 4 << 20, 501));

    f.capture_ok(&line, Captured { stdout: JOURNAL.as_bytes().to_vec(), end: CaptureEnd::TimedOut });
    assert!(t.journal(&q).unwrap().timed_out, "what came before the deadline is shown");
    f.capture_ok(&line, Captured { stdout: JOURNAL.as_bytes().to_vec(), end: CaptureEnd::Capped });
    assert!(t.journal(&q).unwrap().capped);
    f.capture_ok(&line, Captured { stdout: vec![], end: CaptureEnd::Exited(Some(1)) });
    assert_eq!(t.journal(&q).unwrap().entries, vec![], "no match is an empty view");
    f.capture_ok(&line, Captured { stdout: vec![], end: CaptureEnd::Exited(Some(2)) });
    assert!(matches!(t.journal(&q), Err(BackendError::Failed { code: Some(2), .. })));

    let mut bad = JournalQuery::new(Preset::ServiceLogs, 10);
    bad.unit = Some((Scope::System, "--now".into()));
    let before = f.calls().len();
    assert!(t.journal(&bad).is_err());
    assert_eq!(f.calls().len(), before, "an invalid query runs nothing");
}

#[test]
fn follow_reads_have_a_two_second_deadline() {
    let (f, t) = tools();
    let mut q = JournalQuery::new(Preset::Live, 500);
    q.after_cursor = Some("s=1;i=1".into());
    f.capture_ok(&format!("journalctl {}", journal_args(&q).unwrap().join(" ")), done(JOURNAL));
    assert_eq!(t.journal(&q).unwrap().entries.len(), 3);
    let (_, l) = &f.limits()[0];
    assert_eq!((l.deadline, l.max_bytes, l.max_lines), (Duration::from_secs(2), 1 << 20, 1001));
}

#[test]
fn user_action_lines() {
    let (f, t) = tools();
    f.ok("systemctl --user --no-block restart -- -.mount", "");
    f.ok("systemctl --user reset-failed -- example-sync.service", "");
    assert_eq!(t.user_action(UnitAction::Restart, "-.mount"), Ok(()));
    assert_eq!(t.user_action(UnitAction::ResetFailed, "example-sync.service"), Ok(()));
    assert_eq!(f.calls(), ["systemctl --user --no-block restart -- -.mount", "systemctl --user reset-failed -- example-sync.service"]);
    assert!(t.user_action(UnitAction::Restart, "--now").is_err());
    assert_eq!(f.calls().len(), 2, "an invalid name runs nothing");
}

#[test]
fn a_user_action_timeout_is_a_timeout() {
    let (f, t) = tools();
    f.respond("systemctl --user --no-block restart -- example-app.service", Err(ExecError::Timeout));
    assert_eq!(t.user_action(UnitAction::Restart, "example-app.service"), Err(BackendError::Timeout { tool: "systemctl".into() }));
}

#[test]
fn copy_sends_the_text_on_stdin() {
    let (f, t) = tools();
    f.ok("wl-copy --trim-newline", "");
    t.copy(&alpheus_common::exec::argv::Argv::fixed(&["wl-copy", "--trim-newline"]), "report text").unwrap();
    assert_eq!(f.inputs(), [("wl-copy --trim-newline".to_string(), b"report text".to_vec())]);
    assert!(f.calls().iter().all(|c| !c.contains("report text")), "never on the command line");
    f.ok("wl-copy", "");
    assert_eq!(t.copy(&alpheus_common::exec::argv::Argv::fixed(&["wl-copy"]), &"x".repeat(MAX_INPUT)), Ok(()), "a page exactly is fine");
    assert!(
        t.copy(&alpheus_common::exec::argv::Argv::fixed(&["wl-copy"]), &"x".repeat(MAX_INPUT + 1)).is_err(),
        "over a page is refused before anything starts"
    );
    assert_eq!(f.inputs().len(), 2, "the refused one started nothing");
    assert_eq!(t.copy(&alpheus_common::exec::argv::Argv::fixed(&["missing"]), "x"), Err(BackendError::Missing { tool: "missing".into() }));
}

#[test]
fn a_check_reports_its_first_line() {
    let (f, t) = tools();
    let check = |run: &[&str]| Check {
        name: "c".into(),
        run: alpheus_common::exec::argv::Argv::new(run.iter().map(|s| s.to_string()).collect()).unwrap(),
        fix: None,
    };
    f.ok("good", "");
    assert_eq!(t.check(&check(&["good"])), CheckResult { ok: true, detail: String::new() });
    f.respond(
        "bad one",
        Ok(alpheus_common::exec::output::Output {
            code: Some(1),
            stdout: "\n  2 hypridle running\u{1b}[2J\nsecond".into(),
            stderr: "err".into(),
        }),
    );
    assert_eq!(t.check(&check(&["bad", "one"])), CheckResult { ok: false, detail: "2 hypridle running".into() });
    f.respond("quiet", Ok(alpheus_common::exec::output::Output::fail(1, "only on stderr\nmore")));
    assert_eq!(t.check(&check(&["quiet"])).detail, "only on stderr");
    assert_eq!(t.check(&check(&["nothing"])), CheckResult { ok: false, detail: "nothing not found".into() });
    f.respond("slow", Err(ExecError::Timeout));
    assert_eq!(t.check(&check(&["slow"])).detail, "slow is not responding");
    f.respond("long", Ok(alpheus_common::exec::output::Output::fail(1, &"x".repeat(300))));
    assert_eq!(t.check(&check(&["long"])).detail.chars().count(), 120);
}

#[test]
fn the_report_is_built_from_the_reads_and_redacted() {
    use crate::diagnostics::report::host::HostFacts;
    let (f, t) = tools();
    let facts = HostFacts {
        kernel: "6.18.2".into(),
        os: "NixOS 26.05 (Yarara)".into(),
        users: vec!["alice".into()],
        homes: vec!["/home/alice".into()],
        host: Some("host-01".into()),
        machine_id: None,
    };
    let t = t.with_facts(facts);
    f.capture_ok("systemctl list-units --failed --output=json --no-pager", done(FAILED));
    f.capture_ok("systemctl --user list-units --failed --output=json --no-pager", done("[]"));
    f.capture_ok("systemctl show --property=Id,NRestarts,ActiveState,SubState --no-pager *.service", done(SHOW));
    f.capture_ok("systemctl --user show --property=Id,NRestarts,ActiveState,SubState --no-pager *.service", done(""));
    f.capture_ok(
        "coredumpctl list --json=short --no-pager --reverse --since=-7d -n 20",
        done(include_str!("../../../tests/fixtures/diag-coredumps.json")),
    );
    f.capture_ok("systemctl --version", done("systemd 260 (260.5)\n+PAM\n"));
    let errors = r#"{"__CURSOR":"s=1;i=1","__REALTIME_TIMESTAMP":"1700010000000000","SYSLOG_IDENTIFIER":"example-app","MESSAGE":"cannot open /home/alice/data from host-01 at 192.168.1.20"}"#;
    f.capture_ok(
        "journalctl -o json --output-fields=MESSAGE,SYSLOG_IDENTIFIER,_COMM --no-pager -n 200 -b -p err",
        done(&format!("{errors}\n")),
    );
    let text = t.report("Mango", 3);
    assert!(text.starts_with("alpheus diagnostics report, 20") && text.lines().next().unwrap().ends_with(" UTC"), "{text}");
    assert!(text.contains(" · systemd 260 (260.5) · kernel 6.18.2 · Mango · NixOS 26.05 (Yarara)"), "{text}");
    assert!(text.contains("Failed units:") && text.contains("Restarting in a loop: example-sync.service"), "{text}");
    assert!(text.contains("cannot open ~/data from <host> at <ip>"), "redacted before it is shown: {text}");
    assert!(!text.contains("alice") && !text.contains("192.168"), "{text}");
    assert!(text.len() <= MAX_INPUT);
    // Not one command line, environment or id was asked for.
    for (line, _) in f.limits() {
        assert!(!line.contains("_CMDLINE") && !line.contains("_BOOT_ID") && !line.contains("show-environment"), "{line}");
    }
}

#[test]
fn a_failed_read_is_unknown_in_the_report_not_none() {
    let (_f, t) = tools();
    let t = t.with_facts(HostFacts::default());
    let text = t.report("Mango", 3);
    assert!(text.contains("Failed units: unknown") && text.contains("Errors this boot: unknown"), "{text}");
}

#[test]
fn the_system_journal_is_readable_only_when_a_journal_file_opens() {
    use std::os::unix::fs::PermissionsExt;
    let dir = alpheus_common::temp_path::TempPath::dir("journal-readable");
    let machine = dir.join("0123456789abcdef0123456789abcdef");
    std::fs::create_dir_all(&machine).unwrap();
    let tools = |d: &std::path::Path| SystemdTools::new(Arc::new(FakeExecutor::new())).with_journal_dirs(vec![d.to_path_buf()]);
    assert!(!tools(&dir).journal_readable(), "a directory with no journal file");
    let file = machine.join("system.journal");
    std::fs::write(&file, b"x").unwrap();
    assert!(tools(&dir).journal_readable());
    // Not in systemd-journal: the directory lists, the file does not open.
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
    let denied = !tools(&dir).journal_readable();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
    // (root opens anything: the assertion only holds for an ordinary user)
    // SAFETY: geteuid(2) takes no argument and cannot fail.
    let root = unsafe { libc::geteuid() } == 0;
    assert!(denied || root, "a file the user cannot open is not readable");
    assert!(!tools(&dir.join("missing")).journal_readable(), "no such directory");
}

/// A daemon of one connection in the test's directory: reads one request, answers `reply`.
fn serve(dir: &std::path::Path, reply: Reply) -> (SocketPoke, std::thread::JoinHandle<Request>) {
    use alpheus_common::launcher_ipc::decode::RequestDecoder;
    use alpheus_common::launcher_ipc::encode::encode_reply;
    use std::io::{Read, Write};
    let socket = dir.join("alpheus-launcher.sock");
    let _ = std::fs::remove_file(&socket);
    let listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    let h = std::thread::spawn(move || {
        let (mut conn, _) = listener.accept().unwrap();
        let mut decoder = RequestDecoder::new();
        let mut chunk = [0u8; 4096];
        let request = loop {
            let n = conn.read(&mut chunk).unwrap();
            assert!(n > 0, "the client hung up before a whole request");
            if let Some(r) = decoder.feed(&chunk[..n]).unwrap() {
                break r;
            }
        };
        conn.write_all(&encode_reply(&reply)).unwrap();
        request
    });
    (SocketPoke::new(socket), h)
}

/// A daemon that does not know the verb is an ordinary refusal: its text, no special answer.
#[test]
fn an_unknown_request_is_an_ordinary_error() {
    let dir = alpheus_common::temp_path::TempPath::dir("poke-unknown");
    let refusal = "malformed request: unknown request \"failed-refresh\"";
    let (p, h) = serve(&dir, Reply::Error(refusal.into()));
    assert_eq!(p.failed_refresh(), PokeAnswer::Unreachable(refusal.into()));
    h.join().unwrap();
}

#[test]
fn the_poke_sends_failed_refresh_and_reads_the_answer() {
    let dir = alpheus_common::temp_path::TempPath::dir("poke-done");
    let (p, h) = serve(&dir, Reply::Done);
    assert_eq!(p.failed_refresh(), PokeAnswer::Done);
    assert_eq!(h.join().unwrap(), Request::FailedRefresh);
    let (p, h) = serve(&dir, Reply::Error("request deadline passed".into()));
    assert_eq!(p.failed_refresh(), PokeAnswer::Unreachable("request deadline passed".into()));
    h.join().unwrap();
    let (p, h) = serve(&dir, Reply::Cancelled);
    assert!(matches!(p.failed_refresh(), PokeAnswer::Unreachable(_)));
    h.join().unwrap();
}

#[test]
fn no_socket_or_no_listener_is_a_daemon_not_running() {
    let dir = alpheus_common::temp_path::TempPath::dir("poke-absent");
    let p = SocketPoke::new(dir.join("alpheus-launcher.sock"));
    let not_running = PokeAnswer::Unreachable("the alpheus daemon is not running".into());
    assert_eq!(p.failed_refresh(), not_running);
    drop(std::os::unix::net::UnixListener::bind(dir.join("alpheus-launcher.sock")).unwrap());
    assert_eq!(p.failed_refresh(), not_running, "a socket left behind");
}

#[test]
fn no_poke_is_unreachable() {
    assert_eq!(NoPoke.failed_refresh(), PokeAnswer::Unreachable("not wired".into()));
}
