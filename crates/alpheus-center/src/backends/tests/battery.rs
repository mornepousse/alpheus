//! Tests of the client of the daemon's `battery` verbs.

use crate::backends::battery::client::DaemonBattery;
use crate::backends::battery::*;
use alpheus_common::backends::daemon::{NOT_RUNNING, OLDER, UNEXPECTED, serve};
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::temp_path::TempPath;
use alpheus_common::wire::battery::info::BatteryInfo;
use alpheus_common::wire::battery::{BatteryBody, encode};

fn info() -> BatteryBody {
    BatteryBody::On(BatteryInfo {
        limit: Some((75, 80)),
        one_shot: false,
        can_one_shot: true,
        health: Some(87),
        cycles: Some(277),
        on_mains: Some(true),
    })
}

#[test]
fn battery_decodes_the_daemon_body() {
    let dir = TempPath::dir("battery-read");
    let (socket, h) = serve(&dir, Reply::Battery(encode(&info())));
    assert_eq!(DaemonBattery::new(socket).read(), Ok(info()));
    assert_eq!(h.join().unwrap(), Request::Battery);
}

#[test]
fn battery_sends_the_exact_request() {
    let dir = TempPath::dir("battery-ask");
    for full in [true, false] {
        let (socket, h) = serve(&dir, Reply::Done);
        assert_eq!(DaemonBattery::new(socket).ask(full), Ok(()));
        assert_eq!(h.join().unwrap(), Request::BatteryAsk(full));
    }
}

#[test]
fn an_older_daemon_reads_as_older() {
    let dir = TempPath::dir("battery-older");
    let (socket, h) = serve(&dir, Reply::Error("malformed request: unknown request \"battery\"".into()));
    assert_eq!(DaemonBattery::new(socket).read(), Err(OLDER.to_string()));
    h.join().unwrap();
    let (socket, h) = serve(&dir, Reply::Error("not yet".into()));
    assert_eq!(DaemonBattery::new(socket).read(), Err("not yet".to_string()));
    h.join().unwrap();
}

#[test]
fn no_daemon_reads_as_not_running() {
    let dir = TempPath::dir("battery-absent");
    let b = DaemonBattery::new(dir.join("alpheus-launcher.sock"));
    assert_eq!(b.read(), Err(NOT_RUNNING.to_string()));
    assert_eq!(b.ask(true), Err(NOT_RUNNING.to_string()));
}

#[test]
fn an_unreadable_body_is_unexpected() {
    let dir = TempPath::dir("battery-bad");
    let (socket, h) = serve(&dir, Reply::Battery("limit 1\n".into()));
    let e = DaemonBattery::new(socket).read().unwrap_err();
    assert!(e.starts_with("unreadable battery state from the daemon"), "{e}");
    h.join().unwrap();
    let (socket, h) = serve(&dir, Reply::Done);
    assert_eq!(DaemonBattery::new(socket).read(), Err(UNEXPECTED.to_string()));
    h.join().unwrap();
}
