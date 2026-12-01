use super::*;
use alpheus_center::app::run::Options;
use std::io::Read;
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::time::{Duration, Instant};

fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("alpheus-instance-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    d
}

fn read_request(owner: &Owner) -> String {
    let t = Instant::now();
    loop {
        match owner.listener().accept() {
            Ok((mut s, _)) => {
                let mut line = String::new();
                s.read_to_string(&mut line).unwrap();
                return line;
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock && t.elapsed() < Duration::from_secs(2) => sleep(Duration::from_millis(5)),
            Err(e) => panic!("no request: {e}"),
        }
    }
}

fn first(c: io::Result<Claim>) -> Owner {
    match c.unwrap() {
        Claim::First(o) => o,
        Claim::Sent => panic!("expected to own the surface"),
    }
}

#[test]
fn requests_round_trip() {
    let all = [
        Request::Toggle,
        Request::Show { tab: Tab::Sound, preset: None },
        Request::Show { tab: Tab::Diagnostics, preset: Some(Preset::Usb) },
    ];
    for r in all {
        let line = encode(&r);
        assert!(line.ends_with('\n'));
        assert_eq!(decode(&line), Some(r), "{line:?}");
    }
    assert_eq!(encode(&Request::Toggle), "toggle\n");
    assert_eq!(encode(&Request::Show { tab: Tab::Diagnostics, preset: Some(Preset::Usb) }), "show diagnostics usb\n");
}

#[test]
fn a_long_or_unknown_line_is_refused() {
    assert_eq!(decode(&format!("show {}\n", "a".repeat(80))), None);
    assert_eq!(decode(&format!("toggle{}\n", " ".repeat(80))), None);
    // White space other than the single separators is refused, not trimmed away.
    assert_eq!(decode("show sound\t\n"), None);
    assert_eq!(decode("show\tsound\n"), None);
    assert_eq!(decode("show sound \n"), None);
    for bad in ["", "\n", "quit\n", "show\n", "show nowhere\n", "show sound nopreset\n", "show sound usb extra\n", "toggle now\n"] {
        assert_eq!(decode(bad), None, "{bad:?}");
    }
}

#[test]
fn the_tab_flag_makes_a_show_request() {
    let options = Options { tab: Tab::Network, preset: None, tool: None, managed: None };
    assert_eq!(request_for(&options, true), Request::Show { tab: Tab::Network, preset: None });
    assert_eq!(request_for(&options, false), Request::Toggle);
}

#[test]
fn answer_table() {
    let show = Request::Show { tab: Tab::Power, preset: None };
    assert_eq!(answer(Request::Toggle, false), Answer::Close);
    assert_eq!(answer(Request::Toggle, true), Answer::Show);
    assert_eq!(answer(show, false), Answer::Switch(Tab::Power, None));
    assert_eq!(answer(show, true), Answer::Switch(Tab::Power, None));
}

#[test]
fn the_first_claim_owns_and_the_second_sends() {
    let dir = temp_dir("claim");
    let owner = first(claim(&dir, &Request::Toggle));
    assert!(matches!(claim(&dir, &Request::Toggle).unwrap(), Claim::Sent));
    assert_eq!(read_request(&owner), "toggle\n");
    drop(owner);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_stale_socket_without_the_lock_is_replaced() {
    let dir = temp_dir("stale");
    fs::create_dir_all(&dir).unwrap();
    // A crashed instance: its socket file is left, nobody holds the lock.
    drop(UnixListener::bind(dir.join(SOCKET)).unwrap());
    assert!(fs::metadata(dir.join(SOCKET)).unwrap().file_type().is_socket());
    let owner = first(claim(&dir, &Request::Toggle));
    drop(owner);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn dropping_the_owner_removes_the_socket() {
    let dir = temp_dir("drop");
    let owner = first(claim(&dir, &Request::Toggle));
    assert!(dir.join(SOCKET).exists());
    drop(owner);
    assert!(!dir.join(SOCKET).exists());
    // The lock went with it: the next start owns again.
    drop(first(claim(&dir, &Request::Toggle)));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_runtime_dir_is_owner_only() {
    let dir = temp_dir("mode").join("alpheus");
    let owner = first(claim(&dir, &Request::Toggle));
    assert_eq!(fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
    drop(owner);
    let _ = fs::remove_dir_all(dir.parent().unwrap());
}

#[test]
fn a_busy_lock_with_no_listener_gives_up_after_half_a_second() {
    let dir = temp_dir("busy");
    fs::create_dir_all(&dir).unwrap();
    // A lock holder that never binds: an owner stuck in its start.
    let lock = File::create(dir.join(LOCK)).unwrap();
    // SAFETY: flock(2) on a descriptor this test owns.
    assert_eq!(unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) }, 0);
    let t = Instant::now();
    let e = claim(&dir, &Request::Toggle).err().expect("no owner answers");
    assert_eq!(e.kind(), io::ErrorKind::TimedOut);
    assert!(t.elapsed() >= RETRY_FOR && t.elapsed() < Duration::from_secs(3));
    drop(lock);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_lock_released_while_waiting_makes_this_start_the_owner() {
    let dir = temp_dir("released");
    fs::create_dir_all(&dir).unwrap();
    // An owner closing: its lock goes at about 100 ms, its socket is already gone.
    let lock = File::create(dir.join(LOCK)).unwrap();
    // SAFETY: flock(2) on a descriptor this test owns.
    assert_eq!(unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) }, 0);
    let releaser = std::thread::spawn(move || {
        sleep(Duration::from_millis(100));
        drop(lock);
    });
    let owner = first(claim(&dir, &Request::Toggle));
    releaser.join().unwrap();
    drop(owner);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn an_existing_loose_dir_is_made_owner_only() {
    let dir = temp_dir("loose");
    fs::create_dir_all(&dir).unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
    let owner = first(claim(&dir, &Request::Toggle));
    assert_eq!(fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
    drop(owner);
    let _ = fs::remove_dir_all(&dir);
}

fn served(owner: &Owner) -> Vec<Request> {
    let mut out = Vec::new();
    serve(owner.listener(), &mut out);
    out
}

#[test]
fn every_request_waiting_is_served_in_one_event() {
    let dir = temp_dir("backlog");
    let owner = first(claim(&dir, &Request::Toggle));
    // Under the listen backlog (128): connects return at once, nothing is read yet.
    for _ in 0..100 {
        assert!(matches!(claim(&dir, &Request::Toggle).unwrap(), Claim::Sent));
    }
    let got = served(&owner);
    assert_eq!(got.len(), 100, "one readable event empties the queue");
    assert!(got.iter().all(|r| *r == Request::Toggle));
    assert!(served(&owner).is_empty(), "nothing is left to accept");
    drop(owner);
    let _ = fs::remove_dir_all(&dir);
}

/// More starts than the backlog holds: each connect would block once it is full, so every start
/// is served only if the listener is drained as they come.
#[test]
fn many_back_to_back_starts_are_all_served() {
    const N: usize = 400;
    let dir = temp_dir("many");
    let owner = first(claim(&dir, &Request::Toggle));
    let d = dir.clone();
    let starts = std::thread::spawn(move || {
        for _ in 0..N {
            assert!(matches!(claim(&d, &Request::Show { tab: Tab::Sound, preset: None }).unwrap(), Claim::Sent));
        }
    });
    let mut all = Vec::new();
    let t = Instant::now();
    while all.len() < N && t.elapsed() < Duration::from_secs(20) {
        serve(owner.listener(), &mut all);
        sleep(Duration::from_millis(1));
    }
    assert_eq!(all.len(), N);
    starts.join().unwrap();
    drop(owner);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_silent_writer_is_dropped_and_does_not_stall_the_others() {
    let dir = temp_dir("silent");
    let owner = first(claim(&dir, &Request::Toggle));
    let _silent = UnixStream::connect(dir.join(SOCKET)).unwrap();
    assert!(matches!(claim(&dir, &Request::Toggle).unwrap(), Claim::Sent));
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = std::thread::spawn(move || {
        let got = served(&owner);
        tx.send(got).unwrap();
        owner
    });
    let got = rx.recv_timeout(Duration::from_secs(2)).expect("the silent writer stalled the loop");
    assert_eq!(got, vec![Request::Toggle]);
    drop(handle.join().unwrap());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_line_without_an_end_is_dropped() {
    let dir = temp_dir("endless");
    let owner = first(claim(&dir, &Request::Toggle));
    let mut s = UnixStream::connect(dir.join(SOCKET)).unwrap();
    s.write_all(&[b'a'; 200]).unwrap();
    assert!(served(&owner).is_empty());
    drop(owner);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn only_our_own_user_is_heard() {
    let dir = temp_dir("peer");
    let owner = first(claim(&dir, &Request::Toggle));
    let s = UnixStream::connect(dir.join(SOCKET)).unwrap();
    // SAFETY: geteuid(2) takes nothing.
    let me = unsafe { libc::geteuid() };
    assert!(peer_is(&s, me));
    assert!(!peer_is(&s, me.wrapping_add(1)));
    drop(owner);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_writer_dripping_bytes_does_not_stretch_the_wait() {
    let dir = temp_dir("drip");
    let owner = first(claim(&dir, &Request::Toggle));
    let mut s = UnixStream::connect(dir.join(SOCKET)).unwrap();
    let drip = std::thread::spawn(move || {
        for _ in 0..50 {
            if s.write_all(b"t").is_err() {
                return;
            }
            sleep(Duration::from_millis(3));
        }
    });
    let t = Instant::now();
    assert!(served(&owner).is_empty());
    assert!(t.elapsed() < Duration::from_millis(100), "one deadline for the whole line: {:?}", t.elapsed());
    drip.join().unwrap();
    drop(owner);
    let _ = fs::remove_dir_all(&dir);
}
