//! Tests of the client of the daemon's `portal login` verb.

use crate::backends::portal::client::DaemonPortal;
use crate::backends::portal::*;
use alpheus_common::backends::daemon::{NOT_RUNNING, OLDER, UNEXPECTED, serve};
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::temp_path::TempPath;

#[test]
fn portal_sends_the_exact_request() {
    let dir = TempPath::dir("portal-login");
    let (socket, h) = serve(&dir, Reply::Done);
    assert_eq!(DaemonPortal::new(socket).login(), Ok(()));
    assert_eq!(h.join().unwrap(), Request::PortalLogin);
}

#[test]
fn an_older_daemon_reads_as_older() {
    let dir = TempPath::dir("portal-older");
    let (socket, h) = serve(&dir, Reply::Error("malformed request: unknown request \"portal\"".into()));
    assert_eq!(DaemonPortal::new(socket).login(), Err(OLDER.to_string()));
    h.join().unwrap();
    let (socket, h) = serve(&dir, Reply::Error("not yet".into()));
    assert_eq!(DaemonPortal::new(socket).login(), Err("not yet".to_string()));
    h.join().unwrap();
}

#[test]
fn no_daemon_reads_as_not_running_and_a_wrong_answer_is_unexpected() {
    let dir = TempPath::dir("portal-absent");
    assert_eq!(DaemonPortal::new(dir.join("alpheus-launcher.sock")).login(), Err(NOT_RUNNING.to_string()));
    let (socket, h) = serve(&dir, Reply::Cancelled);
    assert_eq!(DaemonPortal::new(socket).login(), Err(UNEXPECTED.to_string()));
    h.join().unwrap();
}
