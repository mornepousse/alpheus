//! Tests of the card turn, on a lock file in the test's own directory.

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use smithay_client_toolkit::reexports::calloop::EventLoop;
use smithay_client_toolkit::reexports::calloop::channel::{Channel, Event};

use super::super::ask::Ask;
use super::super::turn::*;

const WITHIN: Duration = Duration::from_secs(1);

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("alpheus-card-turn-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The turn `ch` delivers within `WITHIN`, read the way a program does: from its loop.
fn arrives(ch: Channel<Turn>) -> Option<Turn> {
    let mut event_loop = EventLoop::<Option<Turn>>::try_new().unwrap();
    event_loop
        .handle()
        .insert_source(ch, |event, (), got| {
            if let Event::Msg(turn) = event {
                *got = Some(turn);
            }
        })
        .unwrap();
    let mut got = None;
    let end = std::time::Instant::now() + WITHIN;
    while got.is_none() && std::time::Instant::now() < end {
        event_loop.dispatch(Some(Duration::from_millis(50)), &mut got).unwrap();
    }
    got
}

fn later(ask: Ask) -> Channel<Turn> {
    match ask {
        Ask::Later(ch) => ch,
        Ask::Now(_) => panic!("the turn was free"),
    }
}

#[test]
fn free_lock_is_now() {
    let d = dir("free");
    assert!(matches!(ask_turn(&d).unwrap(), Ask::Now(_)));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn busy_lock_is_later_then_arrives() {
    let d = dir("busy");
    let first = ask_turn(&d).unwrap();
    assert!(matches!(first, Ask::Now(_)));
    let ch = later(ask_turn(&d).unwrap());
    // Still busy: nothing comes while the first holds it.
    let (tx, rx) = mpsc::channel();
    let waiter = std::thread::spawn(move || tx.send(arrives(ch).is_some()).unwrap());
    std::thread::sleep(Duration::from_millis(200));
    assert!(rx.try_recv().is_err(), "the turn came while the first card held it");
    drop(first);
    assert_eq!(rx.recv_timeout(WITHIN * 2), Ok(true), "the turn arrives once the first lets go");
    waiter.join().unwrap();
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn abandoned_wait_releases() {
    let d = dir("abandoned");
    let first = ask_turn(&d).unwrap();
    let ch = later(ask_turn(&d).unwrap());
    drop(ch);
    drop(first);
    // The waiter takes the lock, finds nobody to give it to and drops it. Asked at once, the turn
    // could be won before the waiter wakes, which would prove nothing: give it the lock first.
    std::thread::sleep(Duration::from_millis(200));
    let end = std::time::Instant::now() + WITHIN;
    loop {
        match ask_turn(&d).unwrap() {
            Ask::Now(_) => break,
            Ask::Later(_) => assert!(std::time::Instant::now() < end, "the abandoned turn was never released"),
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn lock_file_is_private() {
    let d = dir("private");
    let _turn = ask_turn(&d).unwrap();
    let mode = std::fs::metadata(d.join(LOCK_FILE)).unwrap().permissions().mode();
    assert_eq!(mode & 0o077, 0, "{mode:o}");
    let _ = std::fs::remove_dir_all(d);
}
