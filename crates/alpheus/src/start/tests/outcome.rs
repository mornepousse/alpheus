use super::support::args;
use crate::start::outcome::alone_command;
use crate::start::outcome::{Outcome, alone_argv, outcome};
use alpheus_common::config::terminals::Terminals;
use alpheus_common::launcher_ipc::reply::Reply;
use std::io;

#[test]
fn only_an_old_daemon_s_refusal_starts_the_terminal_alone() {
    let refused = |m: &str| outcome(Ok(Reply::Error(m.into())));
    assert_eq!(refused("malformed request: unknown request \"center\""), Outcome::Alone);
    assert_eq!(refused("not a launcher request"), Outcome::Alone);
    assert_eq!(refused("malformed request: bad center word \"x\""), Outcome::Failed);
}

#[test]
fn no_daemon_starts_the_terminal_itself() {
    let argv = alone_argv(&Terminals::default(), &args(&["--tab", "sound"]));
    assert_eq!(argv, ["foot", "--app-id=alpheus", "-e", "alpheus", "--terminal", "--tab", "sound"]);
}

#[test]
fn a_typed_managed_token_never_reaches_the_new_window() {
    let a = alone_argv(&Terminals::default(), &args(&["--managed", "42-1", "--tab", "sound", "--managed=7-8"]));
    assert_eq!(a, ["foot", "--app-id=alpheus", "-e", "alpheus", "--terminal", "--tab", "sound"]);
}

#[test]
fn the_answers_to_the_ask() {
    let err = |k| Err(io::Error::from(k));
    assert_eq!(outcome(Ok(Reply::Done)), Outcome::Done);
    // No daemon, or one that does not know the verb: the terminal starts itself.
    assert_eq!(outcome(err(io::ErrorKind::NotFound)), Outcome::Alone);
    assert_eq!(outcome(err(io::ErrorKind::ConnectionRefused)), Outcome::Alone);
    // A daemon that did not answer may have opened it: no second window.
    assert_eq!(outcome(err(io::ErrorKind::TimedOut)), Outcome::Failed);
    assert_eq!(outcome(Ok(Reply::Busy)), Outcome::Failed);
}

#[test]
fn a_launcher_toml_that_is_not_used_is_said() {
    let dir = std::env::temp_dir().join(format!("alpheus-alone-warning-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("launcher.toml");
    let said = |text: &str| {
        std::fs::write(&path, text).unwrap();
        let mut lines = Vec::new();
        let argv = alone_command(&path, &[], &mut |w| lines.push(w.to_string()));
        (argv[0].clone(), lines)
    };
    assert_eq!(said("terminal = []"), ("foot".to_string(), vec!["launcher.toml: invalid terminal, defaults used".to_string()]));
    assert_eq!(said("terminal = [\"kitty\"]"), ("kitty".to_string(), Vec::new()));
    std::fs::remove_dir_all(&dir).unwrap();
}
