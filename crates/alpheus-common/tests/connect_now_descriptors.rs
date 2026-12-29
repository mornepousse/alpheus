//! `connect_now` and the descriptor `socket(2)` answers. One test in a binary of its own: it closes
//! its standard input and lowers its descriptor limit, which no other test may share.

use alpheus_common::center_control::send::connect_now;
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixListener;

#[test]
fn descriptor_zero_is_a_connection_and_no_descriptor_is_none() {
    let dir = std::env::temp_dir().join(format!("alpheus-connect-now-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let socket = dir.join("s");
    let listener = UnixListener::bind(&socket).unwrap();
    // SAFETY: close(2) of this process's own standard input, which nothing here reads.
    unsafe { libc::close(0) };
    let fd = connect_now(&socket).expect("connected on descriptor 0");
    assert_eq!(fd.as_raw_fd(), 0);
    drop(fd);

    let mut limit = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
    // SAFETY: get/setrlimit(2) on the structs owned here; the limit is this process's own.
    unsafe {
        assert_eq!(libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit), 0);
        let none = libc::rlimit { rlim_cur: 0, rlim_max: limit.rlim_max };
        assert_eq!(libc::setrlimit(libc::RLIMIT_NOFILE, &none), 0);
    }
    let refused = connect_now(&socket).is_none();
    // SAFETY: as above; the soft limit goes back under the unchanged hard one.
    assert_eq!(unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &limit) }, 0);
    drop(listener);
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(refused);
}
