//! Tests of `coredumpctl`'s parser.

use crate::diagnostics::crashes::*;

#[test]
fn the_basename_is_taken_after_cleaning() {
    let json = r#"[{"time":1,"pid":1,"sig":11,"corefile":"present","exe":"/bin/a\u001b]0;x/y\u0007b"}]"#;
    assert_eq!(parse_crashes(json.as_bytes()).unwrap()[0].exe_name, "ab", "a `/` inside an escape sequence is not a separator");
}

#[test]
fn crashes_from_recorded_json() {
    let crashes = parse_crashes(include_bytes!("../../../tests/fixtures/diag-coredumps.json")).unwrap();
    assert_eq!(crashes.len(), 3);
    assert_eq!(
        crashes[0],
        Crash { time_us: 1_763_700_000_000_000, pid: 4242, signal: 11, core_present: true, exe_name: "example-app".into() }
    );
    assert_eq!(crashes[1].exe_name, "example-sync", "basename, escape sequence removed");
    assert!(!crashes[1].core_present);
    assert_eq!((crashes[2].signal, crashes[2].exe_name.as_str()), (0, ""), "no signal, no executable");
    assert!(parse_crashes(b"garbage").is_err());
    assert_eq!(parse_crashes(b"[]"), Ok(vec![]));
}

#[test]
fn signals_are_named() {
    assert_eq!(signal_name(11), "SIGSEGV");
    assert_eq!(signal_name(6), "SIGABRT");
    assert_eq!(signal_name(9), "SIGKILL");
    assert_eq!(signal_name(0), "none");
    assert_eq!(signal_name(200), "SIG?");
}

#[test]
fn the_list_is_bounded() {
    let many: Vec<String> = (0..30).map(|i| format!(r#"{{"time":{i},"pid":1,"sig":11,"corefile":"present","exe":"/bin/x"}}"#)).collect();
    assert_eq!(parse_crashes(format!("[{}]", many.join(",")).as_bytes()).unwrap().len(), MAX_CRASHES);
}
