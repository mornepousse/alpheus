//! Tests of do-not-disturb through the daemon: its file read, its socket asked.

use crate::backends::notifications::client::DaemonDnd;
use crate::backends::notifications::dnd_state::DndState;
use crate::backends::notifications::*;
use alpheus_base::files::state_file::DND_FILE;
use alpheus_common::backends::daemon::NOT_RUNNING;
use alpheus_common::backends::error::BackendError;
use alpheus_common::launcher_ipc::decode::RequestDecoder;
use alpheus_common::launcher_ipc::encode::{encode_reply, encode_request};
use alpheus_common::launcher_ipc::reply::Reply;
use alpheus_common::launcher_ipc::request::Request;
use alpheus_common::launcher_ipc::verbs::dnd::DndVerb;
use alpheus_common::launcher_ipc::verbs::dnd_end::DndEnd;
use alpheus_common::temp_path::TempPath;
use std::io::ErrorKind;
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::time::{Duration, Instant};

/// The next connection, or a failed test after two seconds: a request that never comes must not hang `join()`.
fn accept_within_two_seconds(listener: &UnixListener) -> UnixStream {
    listener.set_nonblocking(true).unwrap();
    let end = Instant::now() + Duration::from_secs(2);
    loop {
        match listener.accept() {
            Ok((conn, _)) => {
                conn.set_nonblocking(false).unwrap();
                conn.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
                return conn;
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock && Instant::now() < end => std::thread::sleep(Duration::from_millis(5)),
            Err(e) => panic!("no connection: {e}"),
        }
    }
}

fn dnd_in(dir: &TempPath) -> DaemonDnd {
    DaemonDnd::new(dir.to_path_buf(), dir.join("alpheus-launcher.sock"))
}

#[test]
fn the_tile_reads_the_daemons_file() {
    let dir = TempPath::dir("dnd-tile");
    let n = dnd_in(&dir);
    assert_eq!(n.dnd_state(), Ok(DndState::default()), "no file: off");
    for text in ["", "until 99\n", "sharing\n"] {
        std::fs::write(dir.join(DND_FILE), text).unwrap();
        assert_eq!(n.dnd_state().map(|s| s.on), Ok(true), "{text:?}");
    }
    std::fs::remove_file(dir.join(DND_FILE)).unwrap();
    assert_eq!(n.dnd_state(), Ok(DndState::default()), "removed: off");
}

#[test]
fn a_timed_dnd_reads_until() {
    let dir = TempPath::dir("dnd-until");
    let n = dnd_in(&dir);
    for (text, until) in [("until 1763229600\n", Some(1_763_229_600)), ("", None), ("sharing\n", None), ("until x\n", None)] {
        std::fs::write(dir.join(DND_FILE), text).unwrap();
        assert_eq!(n.dnd_state(), Ok(DndState { on: true, until }), "{text:?}");
    }
    // A file past the bound is read to its bound only: the end of a long line is never seen.
    std::fs::write(dir.join(DND_FILE), format!("until 1{}", "0".repeat(400))).unwrap();
    assert_eq!(n.dnd_state().map(|s| s.on), Ok(true));
}

/// The exact request the daemon receives for each call, one connection each.
fn requests_of(dir: &TempPath, count: usize) -> std::thread::JoinHandle<Vec<Vec<u8>>> {
    let listener = UnixListener::bind(dir.join("alpheus-launcher.sock")).unwrap();
    std::thread::spawn(move || {
        let mut got = Vec::new();
        for _ in 0..count {
            let mut conn = accept_within_two_seconds(&listener);
            let mut decoder = RequestDecoder::new();
            let mut chunk = [0u8; 256];
            let r = loop {
                let k = conn.read(&mut chunk).unwrap();
                assert!(k > 0);
                if let Some(r) = decoder.feed(&chunk[..k]).unwrap() {
                    break r;
                }
            };
            conn.write_all(&encode_reply(&Reply::Done)).unwrap();
            got.push(encode_request(&r));
        }
        got
    })
}

#[test]
fn a_duration_is_one_dnd_on_request() {
    let dir = TempPath::dir("dnd-end");
    let n = dnd_in(&dir);
    let h = requests_of(&dir, 2);
    n.set_dnd_end(DndEnd::For(1800)).unwrap();
    n.set_dnd_end(DndEnd::Until(1_763_229_600)).unwrap();
    assert_eq!(
        h.join().unwrap(),
        vec![encode_request(&Request::DndOn(DndEnd::For(1800))), encode_request(&Request::DndOn(DndEnd::Until(1_763_229_600)))]
    );
}

#[test]
fn no_state_directory_reads_off() {
    let dir = TempPath::dir("dnd-nodir");
    let n = DaemonDnd::new(dir.join("missing"), dir.join("sock"));
    assert_eq!(n.dnd_state(), Ok(DndState::default()));
    // A directory where the file should be is not the daemon's file.
    std::fs::create_dir(dir.join(DND_FILE)).unwrap();
    assert_eq!(dnd_in(&dir).dnd_state(), Ok(DndState::default()));
}

#[test]
fn a_change_without_a_daemon_says_so() {
    let dir = TempPath::dir("dnd-nodaemon");
    let n = dnd_in(&dir);
    assert_eq!(n.set_dnd(true), Err(BackendError::Daemon(NOT_RUNNING.to_string())));
}

#[test]
fn a_change_is_one_dnd_request() {
    let dir = TempPath::dir("dnd-request");
    let n = dnd_in(&dir);
    let listener = UnixListener::bind(dir.join("alpheus-launcher.sock")).unwrap();
    let h = std::thread::spawn(move || {
        let mut got = Vec::new();
        for _ in 0..2 {
            let mut conn = accept_within_two_seconds(&listener);
            let mut decoder = RequestDecoder::new();
            let mut chunk = [0u8; 256];
            let r = loop {
                let k = conn.read(&mut chunk).unwrap();
                assert!(k > 0);
                if let Some(r) = decoder.feed(&chunk[..k]).unwrap() {
                    break r;
                }
            };
            conn.write_all(&encode_reply(&Reply::Done)).unwrap();
            got.push(encode_request(&r));
        }
        got
    });
    n.set_dnd(true).unwrap();
    n.set_dnd(false).unwrap();
    assert_eq!(h.join().unwrap(), vec![encode_request(&Request::Dnd(DndVerb::On)), encode_request(&Request::Dnd(DndVerb::Off))]);
}

#[test]
fn a_daemon_refusal_is_its_own_sentence() {
    let dir = TempPath::dir("dnd-refused");
    let n = dnd_in(&dir);
    let listener = UnixListener::bind(dir.join("alpheus-launcher.sock")).unwrap();
    let h = std::thread::spawn(move || {
        let mut conn = accept_within_two_seconds(&listener);
        let mut chunk = [0u8; 256];
        let _ = conn.read(&mut chunk).unwrap();
        conn.write_all(&encode_reply(&Reply::Error("nope".into()))).unwrap();
    });
    assert_eq!(n.set_dnd(true), Err(BackendError::Daemon("nope".into())));
    h.join().unwrap();
}
