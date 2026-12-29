//! Tests of the resident's loop, on a bus that is only a socket this test listens on and never
//! answers: no system or session bus.

use super::*;
use crate::polkitd::agent::Agent;
use alpheus_common::polkit_request::probe::probe_helper;
use dbus::channel::Channel;
use std::io::Write as _;
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::mpsc;

/// How often the thread `tid` of this process has gone to sleep.
fn sleeps(tid: i32) -> u64 {
    let status = std::fs::read_to_string(format!("/proc/self/task/{tid}/status")).unwrap();
    status.lines().find_map(|l| l.strip_prefix("voluntary_ctxt_switches:")).unwrap().trim().parse().unwrap()
}

#[test]
fn an_idle_resident_sleeps_until_something_happens() {
    let dir = std::env::temp_dir().join(format!("alpheus-polkit-idle-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let socket = dir.join("bus");
    let _bus = UnixListener::bind(&socket).unwrap();
    let address = format!("unix:path={}", socket.display());
    let (mut signal, signals) = UnixStream::pair().unwrap();
    let (tid_tx, tid_rx) = mpsc::channel();
    let (end_tx, end_rx) = mpsc::channel();
    let resident = std::thread::spawn(move || {
        let mut channel = Channel::open_private(&address).unwrap();
        channel.set_watch_enabled(true);
        let agent = Agent::new(":1.1".into(), Box::new(|| probe_helper(|_| false)));
        let mut resident = Resident { channel, agent, prompt_bin: "/nonexistent".into(), prompt: None };
        // SAFETY: gettid(2) takes nothing and cannot fail.
        tid_tx.send(unsafe { libc::gettid() }).unwrap();
        end_tx.send(matches!(resident.run(&signals.into()), Ending::Signal)).unwrap();
    });
    let tid = tid_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let before = sleeps(tid);
    std::thread::sleep(Duration::from_millis(300));
    let woken = sleeps(tid) - before;
    signal.write_all(b"x").unwrap();
    let by_signal = end_rx.recv_timeout(Duration::from_secs(5)).expect("the signal woke the loop");
    resident.join().unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(by_signal);
    assert!(woken < 10, "woke {woken} times in 300 ms with nothing to do");
}
