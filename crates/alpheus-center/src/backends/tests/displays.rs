//! Tests of the client of the daemon's `outputs` verbs.

use crate::backends::displays::client::DaemonDisplays;
use crate::backends::displays::*;
use alpheus_common::backends::daemon::{NOT_RUNNING, UNEXPECTED};
use alpheus_common::displays::step::Step;
use alpheus_common::displays::testing::*;
use alpheus_common::displays::wire::Snapshot;
use alpheus_common::displays::wire::status::Status;
use alpheus_common::displays::wire::trial_state::TrialState;
use alpheus_common::displays::wire::{decode_desired, encode_snapshot};
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::temp_path::TempPath;
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::thread::JoinHandle;

fn serve(dir: &Path, reply: Reply) -> (DaemonDisplays, JoinHandle<Request>) {
    let (socket, h) = alpheus_common::backends::daemon::serve(dir, reply);
    (DaemonDisplays::new(socket), h)
}

fn sample() -> Snapshot {
    Snapshot { status: Status::Ready, outputs: machine(), trial: TrialState::Open { seconds_left: 9 } }
}

#[test]
fn the_snapshot_is_read_from_the_daemon() {
    let dir = TempPath::dir("displays-snapshot");
    let (d, h) = serve(&dir, Reply::Outputs(encode_snapshot(&sample())));
    assert_eq!(d.snapshot(), Ok(sample()));
    assert_eq!(h.join().unwrap(), Request::Outputs);
}

#[test]
fn a_try_sends_the_steps_and_keep_and_revert_their_verbs() {
    let dir = TempPath::dir("displays-verbs");
    let steps = vec![Step { output: "eDP-1".into(), active: None }, Step { output: "DVI-I-1".into(), active: machine()[1].active.clone() }];
    let (d, h) = serve(&dir, Reply::Done);
    assert_eq!(d.try_(&steps), Ok(()));
    let Request::OutputsTry(body) = h.join().unwrap() else { panic!("not a try") };
    assert_eq!(decode_desired(&body), Ok(steps));
    let (d, h) = serve(&dir, Reply::Done);
    assert_eq!(d.keep(), Ok(()));
    assert_eq!(h.join().unwrap(), Request::OutputsKeep);
    let (d, h) = serve(&dir, Reply::Done);
    assert_eq!(d.revert(), Ok(()));
    assert_eq!(h.join().unwrap(), Request::OutputsRevert);
}

#[test]
fn the_daemons_words_are_shown_as_they_are() {
    let dir = TempPath::dir("displays-error");
    for e in ["displays are off in bar.toml", "the compositor has no output management", "the compositor refused this configuration"] {
        let (d, h) = serve(&dir, Reply::Error(e.into()));
        assert_eq!(d.try_(&[]), Err(e.to_string()));
        h.join().unwrap();
    }
}

#[test]
fn an_unknown_request_is_an_older_daemon() {
    let dir = TempPath::dir("displays-unknown");
    let refusal = "malformed request: unknown request \"outputs\"";
    let (d, h) = serve(&dir, Reply::Error(refusal.into()));
    assert_eq!(d.snapshot(), Err(alpheus_common::backends::daemon::OLDER.to_string()));
    h.join().unwrap();
}

#[test]
fn no_socket_or_no_listener_is_a_daemon_not_running() {
    let dir = TempPath::dir("displays-absent");
    let d = DaemonDisplays::new(dir.join("alpheus-launcher.sock"));
    assert_eq!(d.snapshot(), Err(NOT_RUNNING.to_string()));
    // A socket file left behind by a daemon that died: refused.
    drop(UnixListener::bind(dir.join("alpheus-launcher.sock")).unwrap());
    assert_eq!(d.revert(), Err(NOT_RUNNING.to_string()));
}

#[test]
fn an_answer_of_the_wrong_kind_or_unreadable_is_an_error() {
    let dir = TempPath::dir("displays-unexpected");
    let (d, h) = serve(&dir, Reply::Done);
    assert_eq!(d.snapshot(), Err(UNEXPECTED.to_string()));
    h.join().unwrap();
    let (d, h) = serve(&dir, Reply::Outputs("status maybe\ntrial none\n".into()));
    assert_eq!(d.snapshot(), Err("unreadable displays from the daemon: unknown status".to_string()));
    h.join().unwrap();
    let (d, h) = serve(&dir, Reply::Cancelled);
    assert_eq!(d.keep(), Err(UNEXPECTED.to_string()));
    h.join().unwrap();
}
