//! Tests of the client of the daemon's `shield` verbs.

use crate::backends::shield::client::DaemonShield;
use crate::backends::shield::*;
use alpheus_common::backends::daemon::{NOT_RUNNING, OLDER, serve};
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::launcher_ipc::verbs::shield::ShieldVerb;
use alpheus_common::temp_path::TempPath;
use alpheus_common::wire::shield::blocked_device::BlockedDevice;
use alpheus_common::wire::shield::{ShieldBody, encode};

fn listed() -> ShieldBody {
    ShieldBody::Listed(vec![BlockedDevice { id: 7, vid_pid: "1234:abcd".into(), name: "Example Mouse".into() }])
}

#[test]
fn shield_decodes_the_daemon_body() {
    let dir = TempPath::dir("shield-read");
    let (socket, h) = serve(&dir, Reply::ShieldDevices(encode(&listed())));
    assert_eq!(DaemonShield::new(socket).devices(), Ok(listed()));
    assert_eq!(h.join().unwrap(), Request::ShieldDevices);
}

#[test]
fn shield_sends_the_exact_request() {
    let dir = TempPath::dir("shield-ask");
    let (socket, h) = serve(&dir, Reply::Done);
    assert_eq!(DaemonShield::new(socket).allow(7), Ok(()));
    assert_eq!(h.join().unwrap(), Request::ShieldAllowId(7));
    let (socket, h) = serve(&dir, Reply::Done);
    assert_eq!(DaemonShield::new(socket).toggle(), Ok(()));
    assert_eq!(h.join().unwrap(), Request::Shield(ShieldVerb::Toggle));
}

#[test]
fn an_older_daemon_reads_as_older() {
    let dir = TempPath::dir("shield-older");
    let (socket, h) = serve(&dir, Reply::Error("malformed request: unknown shield word \"devices\"".into()));
    assert_eq!(DaemonShield::new(socket).devices(), Err(OLDER.to_string()));
    h.join().unwrap();
    let (socket, h) = serve(&dir, Reply::Error("malformed request: unknown request \"shield\"".into()));
    assert_eq!(DaemonShield::new(socket).allow(3), Err(OLDER.to_string()));
    h.join().unwrap();
    let (socket, h) = serve(&dir, Reply::Error("not yet".into()));
    assert_eq!(DaemonShield::new(socket).devices(), Err("not yet".to_string()));
    h.join().unwrap();
}

#[test]
fn no_daemon_reads_as_not_running() {
    let dir = TempPath::dir("shield-absent");
    let s = DaemonShield::new(dir.join("alpheus-launcher.sock"));
    assert_eq!(s.devices(), Err(NOT_RUNNING.to_string()));
    assert_eq!(s.allow(1), Err(NOT_RUNNING.to_string()));
}

#[test]
fn an_unreadable_body_is_unexpected() {
    let dir = TempPath::dir("shield-bad");
    let (socket, h) = serve(&dir, Reply::ShieldDevices("listed 1\n".into()));
    let e = DaemonShield::new(socket).devices().unwrap_err();
    assert!(e.starts_with("unreadable Shield state from the daemon"), "{e}");
    h.join().unwrap();
}
