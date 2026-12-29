//! Tests of the client of the daemon's `night-light` verbs.

use crate::backends::night::client::DaemonNightLight;
use crate::backends::night::*;
use alpheus_common::backends::daemon::{NOT_RUNNING, OLDER, serve};
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::launcher_ipc::verbs::night_set::NightSet;
use alpheus_common::temp_path::TempPath;
use alpheus_common::wire::night::state::NightState;
use alpheus_common::wire::night::{NightBody, encode};

fn body() -> NightBody {
    NightBody::On { state: NightState::OnUntil(432), in_use: true }
}

#[test]
fn night_light_decodes_the_daemon_body() {
    let dir = TempPath::dir("night-read");
    let (socket, h) = serve(&dir, Reply::NightLight(encode(&body())));
    assert_eq!(DaemonNightLight::new(socket).read(), Ok(body()));
    assert_eq!(h.join().unwrap(), Request::NightLight);
}

#[test]
fn night_light_sends_the_exact_request() {
    let dir = TempPath::dir("night-set");
    for to in NightSet::ALL {
        let (socket, h) = serve(&dir, Reply::Done);
        assert_eq!(DaemonNightLight::new(socket).set(to), Ok(()));
        assert_eq!(h.join().unwrap(), Request::NightLightSet(to));
    }
}

#[test]
fn an_older_daemon_reads_as_older() {
    let dir = TempPath::dir("night-older");
    let (socket, h) = serve(&dir, Reply::Error("malformed request: unknown request \"night-light\"".into()));
    assert_eq!(DaemonNightLight::new(socket).read(), Err(OLDER.to_string()));
    h.join().unwrap();
    let (socket, h) = serve(&dir, Reply::Error("not yet".into()));
    assert_eq!(DaemonNightLight::new(socket).set(NightSet::On), Err("not yet".to_string()));
    h.join().unwrap();
}

#[test]
fn no_daemon_reads_as_not_running() {
    let dir = TempPath::dir("night-absent");
    let n = DaemonNightLight::new(dir.join("alpheus-launcher.sock"));
    assert_eq!(n.read(), Err(NOT_RUNNING.to_string()));
    assert_eq!(n.set(NightSet::Off), Err(NOT_RUNNING.to_string()));
}

#[test]
fn an_unreadable_body_is_unexpected() {
    let dir = TempPath::dir("night-bad");
    let (socket, h) = serve(&dir, Reply::NightLight("on-until 24:00\nin-use no\n".into()));
    let e = DaemonNightLight::new(socket).read().unwrap_err();
    assert!(e.starts_with("unreadable night light state from the daemon"), "{e}");
    h.join().unwrap();
}
