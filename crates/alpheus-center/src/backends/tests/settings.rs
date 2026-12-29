//! Tests of the client of the daemon's `settings` verbs.

use crate::backends::settings::client::DaemonSettings;
use crate::backends::settings::testing::FakeSettings;
use crate::backends::settings::verdict::Verdict;
use crate::backends::settings::*;
use alpheus_common::backends::daemon::{NOT_RUNNING, OLDER, UNEXPECTED, serve};
use alpheus_common::backends::error::BackendError;
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::launcher_ipc::verbs::settings::SettingsVerb;
use alpheus_common::settings::keys;
use alpheus_common::settings::keys::page::Page;
use alpheus_common::temp_path::TempPath;
use alpheus_common::wire::settings::origin::Origin;
use alpheus_common::wire::settings::row::Row;
use alpheus_common::wire::settings::{SettingsBody, encode, encode_apps};

fn body() -> SettingsBody {
    let key = keys::key("height").unwrap();
    SettingsBody {
        rows: vec![Row { key, origin: Origin::Saved, value: "26".into(), file_value: Some("24".into()), note: None }],
        shield: false,
    }
}

#[test]
fn no_socket_reads_not_running() {
    let dir = TempPath::dir("settings-absent");
    let s = DaemonSettings::new(dir.join("alpheus-launcher.sock"));
    let not_running = Err(BackendError::Daemon(NOT_RUNNING.into()));
    assert_eq!(s.list(), not_running);
    assert_eq!(s.check("height", "24"), Err(BackendError::Daemon(NOT_RUNNING.into())));
    assert_eq!(s.set("height", "24"), Err(BackendError::Daemon(NOT_RUNNING.into())));
    assert_eq!(s.apps(), Err(BackendError::Daemon(NOT_RUNNING.into())));
}

#[test]
fn an_error_reply_is_the_daemons_words() {
    let dir = TempPath::dir("settings-error");
    let (socket, h) = serve(&dir, Reply::Error("height 99 out of range 12 to 64 px".into()));
    assert_eq!(DaemonSettings::new(socket).set("height", "99"), Err(BackendError::Daemon("height 99 out of range 12 to 64 px".into())));
    h.join().unwrap();
    let (socket, h) = serve(&dir, Reply::Error("malformed request: unknown request \"settings\"".into()));
    assert_eq!(DaemonSettings::new(socket).list(), Err(BackendError::Daemon(OLDER.into())));
    h.join().unwrap();
    let (socket, h) = serve(&dir, Reply::Error("not yet".into()));
    assert_eq!(DaemonSettings::new(socket).list(), Err(BackendError::Daemon("not yet".into())));
    h.join().unwrap();
}

#[test]
fn each_verb_sends_its_request_and_reads_its_reply() {
    let dir = TempPath::dir("settings-verbs");
    let ask = |reply: Reply| serve(&dir, reply);
    let (socket, h) = ask(Reply::Settings(encode(&body()).unwrap()));
    assert_eq!(DaemonSettings::new(socket).list(), Ok(body()));
    assert_eq!(h.join().unwrap(), Request::Settings(SettingsVerb::List));
    let (socket, h) = ask(Reply::Done);
    assert_eq!(DaemonSettings::new(socket).check("height", "24"), Ok(Verdict::Applies));
    assert_eq!(h.join().unwrap(), Request::Settings(SettingsVerb::Check { key: "height".into(), value: "24".into() }));
    let (socket, h) = ask(Reply::Restart("start the Bluetooth reader".into()));
    assert_eq!(DaemonSettings::new(socket).check("modules", "[\"bluetooth\"]"), Ok(Verdict::Restarts("start the Bluetooth reader".into())));
    h.join().unwrap();
    let (socket, h) = ask(Reply::Restart("why".into()));
    assert_eq!(DaemonSettings::new(socket).check_reset("height"), Ok(Verdict::Restarts("why".into())));
    assert_eq!(h.join().unwrap(), Request::Settings(SettingsVerb::CheckReset("height".into())));
    let (socket, h) = ask(Reply::Done);
    assert_eq!(DaemonSettings::new(socket).check_reset_page(Page::Bar), Ok(Verdict::Applies));
    assert_eq!(h.join().unwrap(), Request::Settings(SettingsVerb::CheckResetPage(Page::Bar)));
    let (socket, h) = ask(Reply::Done);
    assert_eq!(DaemonSettings::new(socket).set("height", "24"), Ok(()));
    assert_eq!(h.join().unwrap(), Request::Settings(SettingsVerb::Set { key: "height".into(), value: "24".into() }));
    let (socket, h) = ask(Reply::Done);
    assert_eq!(DaemonSettings::new(socket).reset("height"), Ok(()));
    assert_eq!(h.join().unwrap(), Request::Settings(SettingsVerb::Reset("height".into())));
    let (socket, h) = ask(Reply::Done);
    assert_eq!(DaemonSettings::new(socket).reset_page(Page::Bar), Ok(()));
    assert_eq!(h.join().unwrap(), Request::Settings(SettingsVerb::ResetPage(Page::Bar)));
    let (socket, h) = ask(Reply::Settings("height = 26\n".into()));
    assert_eq!(DaemonSettings::new(socket).toml(Page::Bar), Ok("height = 26\n".into()));
    assert_eq!(h.join().unwrap(), Request::Settings(SettingsVerb::Toml(Page::Bar)));
    let apps: Vec<String> = ["Fictional Chat", "Example Mail"].map(Into::into).into();
    let (socket, h) = ask(Reply::Settings(encode_apps(&apps).unwrap()));
    assert_eq!(DaemonSettings::new(socket).apps(), Ok(apps));
    assert_eq!(h.join().unwrap(), Request::Settings(SettingsVerb::Apps));
}

#[test]
fn a_wrong_or_unreadable_reply_is_unexpected() {
    let dir = TempPath::dir("settings-bad");
    let (socket, h) = serve(&dir, Reply::Done);
    assert!(matches!(DaemonSettings::new(socket).list(), Err(BackendError::Daemon(m)) if m == UNEXPECTED));
    h.join().unwrap();
    let (socket, h) = serve(&dir, Reply::Settings("nope\n".into()));
    assert!(matches!(DaemonSettings::new(socket).list(), Err(BackendError::Daemon(m)) if m.starts_with("unreadable settings")));
    h.join().unwrap();
    let (socket, h) = serve(&dir, Reply::Settings("a\na\n".into()));
    assert!(matches!(DaemonSettings::new(socket).apps(), Err(BackendError::Daemon(m)) if m.starts_with("unreadable apps")));
    h.join().unwrap();
}

#[test]
fn the_fake_records_each_ask_in_order() {
    let f = FakeSettings::new(body());
    assert_eq!(f.list(), Ok(body()));
    assert_eq!(f.check("height", "24"), Ok(Verdict::Applies));
    *f.verdict.lock().unwrap() = Verdict::Restarts("why".into());
    assert_eq!(f.check("modules", "[]"), Ok(Verdict::Restarts("why".into())));
    f.set("height", "24").unwrap();
    f.reset("height").unwrap();
    f.reset_page(Page::Launcher).unwrap();
    *f.toml.lock().unwrap() = "height = 24\n".into();
    assert_eq!(f.toml(Page::Bar).as_deref(), Ok("height = 24\n"));
    *f.apps.lock().unwrap() = vec!["Example Mail".into()];
    assert_eq!(f.apps(), Ok(vec!["Example Mail".into()]));
    assert_eq!(
        f.asks(),
        ["list", "check height 24", "check modules []", "set height 24", "reset height", "reset-page launcher", "toml bar", "apps"]
    );
    *f.next_error.lock().unwrap() = Some("boom".into());
    assert_eq!(f.set("height", "30"), Err(BackendError::Daemon("boom".into())));
    assert_eq!(f.asks().last().map(String::as_str), Some("set height 30"), "a failed ask is still recorded");
    assert_eq!(f.set("height", "31"), Ok(()), "the error was for one ask");
}
