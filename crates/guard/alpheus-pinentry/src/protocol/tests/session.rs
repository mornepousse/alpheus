//! Tests of the pure Assuan session: what each command changes and what it answers.

use std::time::Duration;

use crate::protocol::assuan::MAX_LINE;
use crate::protocol::card_ask::CardAsk;
use crate::protocol::session::{ERR_LINE_TOO_LONG, ERR_PARAMETER, ERR_UNKNOWN, LIMIT, Session};
use crate::protocol::step::Step;

fn session() -> Session {
    Session::default()
}

fn ok(step: Step) {
    assert!(matches!(step, Step::Reply("OK")), "{step:?}");
}

#[test]
fn the_greeting_is_assuans() {
    assert_eq!(Session::greeting(), "OK Pleased to meet you");
}

#[test]
fn setdesc_then_getpin_asks_a_pin() {
    let mut s = session();
    ok(s.line("SETDESC Please%20unlock%20the%20card"));
    ok(s.line("SETPROMPT PIN:"));
    ok(s.line("SETTITLE Card"));
    assert!(matches!(s.line("GETPIN"), Step::Card(CardAsk::Pin)));
    assert_eq!(s.texts.desc, "Please unlock the card");
    assert_eq!(s.texts.prompt, "PIN:");
    assert_eq!(s.texts.title, "Card");
}

#[test]
fn commands_are_case_insensitive() {
    let mut s = session();
    ok(s.line("setdesc x"));
    assert!(matches!(s.line("getpin"), Step::Card(CardAsk::Pin)));
    assert_eq!(s.texts.desc, "x");
}

#[test]
fn confirm_two_and_one_button() {
    let mut s = session();
    assert!(matches!(s.line("CONFIRM"), Step::Card(CardAsk::Confirm { one_button: false })));
    assert!(matches!(s.line("CONFIRM --one-button"), Step::Card(CardAsk::Confirm { one_button: true })));
}

#[test]
fn message_is_one_button() {
    assert!(matches!(session().line("MESSAGE"), Step::Card(CardAsk::Confirm { one_button: true })));
}

#[test]
fn settimeout_is_capped_at_five_minutes() {
    let mut s = session();
    ok(s.line("SETTIMEOUT 900"));
    assert_eq!(s.timeout, Some(Duration::from_secs(300)));
    ok(s.line("SETTIMEOUT 2"));
    assert_eq!(s.timeout, Some(Duration::from_secs(2)));
    assert_eq!(s.deadline(), Duration::from_secs(2));
    // 0 (or garbage) means no timeout of the caller's: the 5-minute limit stays.
    ok(s.line("SETTIMEOUT 0"));
    assert_eq!(s.timeout, None);
    assert_eq!(s.deadline(), LIMIT);
    ok(s.line("SETTIMEOUT soon"));
    assert_eq!(s.deadline(), LIMIT);
}

#[test]
fn unknown_command_errs() {
    assert!(matches!(session().line("INQUIRE QUALITY x"), Step::Reply("ERR 536871187 Unknown IPC command")));
    assert!(matches!(session().line("FROBNICATE"), Step::Reply(ERR_UNKNOWN)));
}

#[test]
fn a_too_long_line_errs_and_changes_nothing() {
    let mut s = session();
    let long = format!("SETDESC {}", "a".repeat(MAX_LINE));
    assert!(matches!(s.line(&long), Step::Reply(ERR_LINE_TOO_LONG)));
    assert_eq!(s.texts.desc, "");
}

#[test]
fn allow_external_password_cache_is_ignored() {
    let mut s = session();
    ok(s.line("OPTION allow-external-password-cache"));
    ok(s.line("SETKEYINFO n/0123456789ABCDEF"));
    let steps = [s.line("GETPIN"), s.line("GETINFO flavor"), s.line("CONFIRM")];
    for step in &steps {
        let text = match step {
            Step::Reply(r) => r.to_string(),
            Step::Info(i) => i.clone(),
            _ => String::new(),
        };
        assert!(!text.contains("PASSWORD_FROM_CACHE"), "{step:?}");
    }
    assert!(matches!(steps[0], Step::Card(CardAsk::Pin)), "the PIN is asked, never taken from a cache");
}

#[test]
fn accepted_and_unused_commands_answer_ok() {
    let mut s = session();
    for line in ["OPTION ttyname=/dev/pts/1", "OPTION lc-ctype=C", "SETQUALITYBAR", "SETGENPIN Generate", "RESET", "NOP"] {
        ok(s.line(line));
    }
}

#[test]
fn getinfo_flavor() {
    let mut s = session();
    assert!(matches!(s.line("GETINFO flavor"), Step::Info(ref i) if i == "alpheus"));
    assert!(matches!(s.line("GETINFO version"), Step::Info(ref i) if i == env!("CARGO_PKG_VERSION")));
    assert!(matches!(s.line("GETINFO pid"), Step::Info(ref i) if *i == std::process::id().to_string()));
    assert!(matches!(s.line("GETINFO colour"), Step::Reply(ERR_PARAMETER)));
}

#[test]
fn multiline_desc_keeps_newlines() {
    let mut s = session();
    ok(s.line("SETDESC a%0Ab"));
    assert_eq!(s.texts.desc, "a\nb");
}

#[test]
fn labels_and_repeat_are_kept() {
    let mut s = session();
    ok(s.line("SETOK _Unlock"));
    ok(s.line("SETCANCEL _Cancel"));
    ok(s.line("SETNOTOK _No"));
    ok(s.line("SETREPEAT Repeat:"));
    ok(s.line("SETREPEATERROR does%20not%20match"));
    ok(s.line("SETREPEATOK match"));
    assert_eq!(s.texts.ok.as_deref(), Some("_Unlock"));
    assert_eq!(s.texts.cancel.as_deref(), Some("_Cancel"));
    assert_eq!(s.texts.notok.as_deref(), Some("_No"));
    assert_eq!(s.texts.repeat.as_deref(), Some("Repeat:"));
    assert_eq!(s.texts.repeat_error.as_deref(), Some("does not match"));
    // SETREPEAT with no prompt still asks for the repeat.
    ok(s.line("SETREPEAT"));
    assert_eq!(s.texts.repeat.as_deref(), Some(""));
}

#[test]
fn seterror_stays_until_the_answer() {
    let mut s = session();
    ok(s.line("SETERROR Bad%20PIN"));
    ok(s.line("SETREPEAT"));
    assert!(matches!(s.line("GETPIN"), Step::Card(CardAsk::Pin)));
    assert_eq!(s.texts.error.as_deref(), Some("Bad PIN"));
    s.answered();
    assert_eq!(s.texts.error, None);
    assert_eq!(s.texts.repeat, None, "a repeat is asked for one GETPIN");
}

#[test]
fn bye_ends_and_comments_are_silent() {
    let mut s = session();
    assert!(matches!(s.line("BYE"), Step::Bye));
    assert!(matches!(s.line("# a comment"), Step::Quiet));
    assert!(matches!(s.line(""), Step::Quiet));
}
