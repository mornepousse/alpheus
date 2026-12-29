//! What a decode thread's ending does on the leaf (`Wallpaper::finish`): the bubble's answer after
//! `next` walked over a refused file, and `then` started for a set that worked. No compositor: the
//! `wl_shm` is inert and there is no backdrop to paint. No process runs: a `FakeExecutor`.

use crate::features::wallpaper::app::choice::Step;
use crate::features::wallpaper::app::{Out, Wallpaper};
use crate::features::wallpaper::decode::refused::Refused;
use crate::features::wallpaper::job::intent::Intent;
use crate::features::wallpaper::job::purpose::Purpose;
use alpheus_base::files::testing::TempDir;
use alpheus_common::exec::argv::Argv;
use alpheus_common::exec::fake::FakeExecutor;
use smithay_client_toolkit::reexports::client::protocol::wl_shm::WlShm;
use smithay_client_toolkit::reexports::client::{Connection, Proxy};
use smithay_client_toolkit::shm::Shm;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;

/// A `wl_shm` of no compositor: its connection is one end of a socket pair of this test.
fn inert_shm() -> (Shm, Connection, UnixStream) {
    let (ours, theirs) = UnixStream::pair().unwrap();
    let connection = Connection::from_socket(ours).unwrap();
    let shm = Shm::from(WlShm::inert(connection.backend().downgrade()));
    (shm, connection, theirs)
}

/// A set that neither saves nor, unless asked, starts anything.
fn set(name: &str, run_then: bool) -> Intent {
    Intent { name: name.into(), purpose: Purpose::Set { run_then, remember: false } }
}

#[test]
fn a_walk_over_a_refused_file_says_whether_it_reached_another() {
    let d = TempDir::new("wp-finish-walk");
    for name in ["a.png", "b.png"] {
        std::fs::write(d.join(name), b"").unwrap();
    }
    let (shm, _connection, _peer) = inert_shm();
    let exec = FakeExecutor::new();
    for (second, reached) in [(Ok(()), true), (Err(Refused::NotAnImage), false)] {
        let mut w = Wallpaper { dir: d.join(""), step: Step::of("a.png"), ..Wallpaper::default() };
        let (first, _) = w.job.ask(set("a.png", false)).unwrap();
        let Out::Run(next, intent) = w.finish(first, Err(Refused::NotAnImage), &shm, &exec) else {
            panic!("the walk goes on to the next file")
        };
        assert_eq!(&*intent.name, "b.png");
        assert_eq!(w.finish(next, second, &shm, &exec), Out::Unreadable(reached, None));
    }
}

#[test]
fn a_set_that_ends_well_starts_then_with_the_file() {
    let d = TempDir::new("wp-finish-then");
    // Looked up before it is started, so it must exist; the executor is fake, it never runs.
    let program = d.join("fake-then");
    std::fs::write(&program, b"#!/bin/sh\n").unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let program = program.to_string_lossy().into_owned();
    let (shm, _connection, _peer) = inert_shm();
    let exec = FakeExecutor::new();
    let mut w =
        Wallpaper { dir: d.join(""), then: Some(Argv::new(vec![program.clone(), "{file}".into()]).unwrap()), ..Wallpaper::default() };
    let (generation, _) = w.job.ask(set("a.png", true)).unwrap();
    assert_eq!(w.finish(generation, Ok(()), &shm, &exec), Out::Nothing);
    let started = format!("{program} {}", d.join("a.png").display());
    let calls = exec.calls();
    assert!(calls.iter().any(|c| c.ends_with(&started)), "{calls:?}");
}
