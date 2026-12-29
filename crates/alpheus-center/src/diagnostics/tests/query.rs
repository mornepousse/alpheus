//! Tests of the journal query's arguments.

use crate::diagnostics::query::priority::Priority;
use crate::diagnostics::query::scope::Scope;
use crate::diagnostics::query::*;
use alpheus_common::diagnostics::query::preset::Preset;

fn args(q: &JournalQuery) -> Vec<String> {
    journal_args(q).unwrap()
}

fn with_prefix(rest: &[&str]) -> Vec<String> {
    PREFIX.iter().chain(rest.iter()).map(|s| s.to_string()).collect()
}

#[test]
fn every_preset_slug_round_trips_and_is_a_word() {
    let slugs = ["errors", "usb", "suspend", "oom", "thermal", "network", "live", "service"];
    for (p, want) in Preset::ALL.into_iter().zip(slugs) {
        assert_eq!(p.slug(), want);
        assert_eq!(Preset::from_slug(want), Some(p));
    }
    assert_eq!(Preset::from_slug("Errors"), None, "the slug is exact");
    assert_eq!(Preset::from_slug(""), None);
    assert_eq!(Preset::from_slug("service logs"), None);
}

#[test]
fn every_preset_builds_its_exact_arguments() {
    let q = |p| JournalQuery::new(p, 500);
    assert_eq!(args(&q(Preset::ErrorsThisBoot)), with_prefix(&["-n", "500", "-b", "-p", "err"]));
    assert_eq!(args(&q(Preset::Usb)), with_prefix(&["-n", "500", "-b", "-k", "--grep=usb", "--case-sensitive=false"]));
    assert_eq!(
        args(&q(Preset::SuspendResume)),
        with_prefix(&["-n", "500", "-b", "--grep=suspend|resume|hibernate|wakeup|sleep", "--case-sensitive=false"])
    );
    assert_eq!(
        args(&q(Preset::OutOfMemory)),
        with_prefix(&["-n", "500", "-b", "-k", "--grep=oom|killed process|out of memory", "--case-sensitive=false"])
    );
    assert_eq!(args(&q(Preset::Thermal)), with_prefix(&["-n", "500", "-b", "-k", "--grep=thermal|throttl", "--case-sensitive=false"]));
    assert_eq!(args(&q(Preset::NetworkManager)), with_prefix(&["-n", "500", "-b", "--unit=NetworkManager.service"]));
    assert_eq!(args(&q(Preset::Live)), with_prefix(&["-n", "500"]));
    let mut service = q(Preset::ServiceLogs);
    service.unit = Some((Scope::System, "example-sync.service".into()));
    assert_eq!(args(&service), with_prefix(&["-n", "500", "--unit=example-sync.service"]));
    assert_eq!(Preset::ALL.map(Preset::label).len(), 8);
    assert!(Preset::Live.follows() && Preset::Usb.follows() && !Preset::Thermal.follows());
}

#[test]
fn the_report_asks_for_three_fields_and_nothing_else() {
    let a = args(&JournalQuery::report_errors(200));
    assert_eq!(a, ["-o", "json", "--output-fields=MESSAGE,SYSLOG_IDENTIFIER,_COMM", "--no-pager", "-n", "200", "-b", "-p", "err"]);
    assert!(!a.join(" ").contains("_CMDLINE") && !a.join(" ").contains("_PID"));
}

#[test]
fn a_user_unit_reads_the_user_journal() {
    let mut q = JournalQuery::new(Preset::ServiceLogs, 100);
    q.unit = Some((Scope::User, "example-app.service".into()));
    assert_eq!(args(&q), with_prefix(&["-n", "100", "--user", "--unit=example-app.service"]));
}

#[test]
fn a_dash_unit_is_attached() {
    let mut q = JournalQuery::new(Preset::ServiceLogs, 100);
    q.unit = Some((Scope::System, "-.mount".into()));
    assert_eq!(args(&q), with_prefix(&["-n", "100", "--unit=-.mount"]));
}

#[test]
fn an_injected_unit_or_cursor_is_refused() {
    for bad in ["--now", "a b.service", "", "x;rm.service", "--vacuum-size=1.service\n"] {
        let mut q = JournalQuery::new(Preset::ServiceLogs, 100);
        q.unit = Some((Scope::System, bad.into()));
        assert!(journal_args(&q).is_err(), "{bad:?}");
    }
    for bad in ["", "a b", "--flush", "é", "x\ny"] {
        let mut q = JournalQuery::new(Preset::Live, 100);
        q.after_cursor = Some(bad.into());
        // A leading dash is harmless once attached (`--after-cursor=--flush`): only the space
        // and non-printable ones are refused, and the empty one.
        assert_eq!(journal_args(&q).is_err(), bad != "--flush", "{bad:?}");
    }
}

#[test]
fn follow_has_no_line_count() {
    let mut q = JournalQuery::new(Preset::Live, 500);
    q.after_cursor = Some("s=abc;i=1".into());
    let a = args(&q);
    assert!(!a.contains(&"-n".to_string()), "{a:?}");
    assert_eq!(a, with_prefix(&["--after-cursor=s=abc;i=1"]));
}

#[test]
fn a_follow_read_with_nothing_held_goes_from_a_time() {
    let mut q = JournalQuery::new(Preset::Live, 500);
    q.since = Some(1_763_700_000);
    assert_eq!(args(&q), with_prefix(&["-n", "500", "--since=@1763700000"]));
}

#[test]
fn filters_priority_and_window() {
    let mut q = JournalQuery::new(Preset::Live, 20_000);
    q.priority = Priority::Warning;
    q.since_until = Some((1_763_699_940, 1_763_700_005));
    assert_eq!(args(&q), with_prefix(&["-n", "5000", "-p", "warning", "--since=@1763699940", "--until=@1763700005"]), "lines clamped");
    let mut zero = JournalQuery::new(Preset::Live, 0);
    zero.priority = Priority::Info;
    assert_eq!(args(&zero), with_prefix(&["-n", "1", "-p", "info"]));
    let cycle: Vec<Priority> = std::iter::successors(Some(Priority::Any), |p| Some(p.next())).take(6).collect();
    assert_eq!(cycle, [Priority::Any, Priority::Err, Priority::Warning, Priority::Notice, Priority::Info, Priority::Any]);
}
