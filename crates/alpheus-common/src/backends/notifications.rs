//! Do not disturb: read from the file the daemon keeps, changed by asking the daemon.
//!
//! The daemon writes `dnd` in the state directory whenever the state changes (`dnd_file`), so the
//! tile reads that file: absent is off, a file with any text is on. A change is the daemon's own `dnd on` or
//! `dnd off` request over the launcher's owner-only socket, as the bar's verbs do; with no daemon
//! the change reports it, and the tile still shows the file's state.
//!
//! Never:
//! - write the file: only the daemon does;
//! - run a command: the daemon is the interface;
//! - panic on a missing directory or an unreadable file: that reads as off.
//!
//! See: docs/features/control-center.md, docs/features/notifications.md.

use super::{BResult, BackendError};
use crate::backends::displays::NOT_RUNNING;
use crate::dnd_file::DND_FILE;
use crate::launcher_ipc::{DndVerb, Reply, Request, exchange_waiting};
use std::io::ErrorKind;
use std::path::PathBuf;

pub trait Notifications: Send + Sync {
    fn dnd(&self) -> BResult<bool>;
    fn set_dnd(&self, on: bool) -> BResult<()>;
}

/// Do-not-disturb through the daemon: its file to read, its socket to ask.
pub struct DaemonDnd {
    state_dir: PathBuf,
    socket: PathBuf,
}

impl DaemonDnd {
    pub fn new(state_dir: PathBuf, socket: PathBuf) -> Self {
        DaemonDnd { state_dir, socket }
    }
}

impl Notifications for DaemonDnd {
    fn dnd(&self) -> BResult<bool> {
        // A regular file means on, whatever it says (an end or a share only qualifies it; the
        // daemon removes it when the state ends). A symlink or a directory is not the daemon's file.
        let on = std::fs::symlink_metadata(self.state_dir.join(DND_FILE)).is_ok_and(|m| m.file_type().is_file());
        Ok(on)
    }

    fn set_dnd(&self, on: bool) -> BResult<()> {
        let request = Request::Dnd(if on { DndVerb::On } else { DndVerb::Off });
        match exchange_waiting(&self.socket, &request, request.reply_timeout()) {
            Ok(Reply::Done) => Ok(()),
            Ok(Reply::Error(e)) => Err(BackendError::Daemon(e)),
            Ok(_) => Err(BackendError::Daemon(super::displays::UNEXPECTED.into())),
            Err(e) => Err(BackendError::Daemon(match e.kind() {
                ErrorKind::NotFound | ErrorKind::ConnectionRefused => NOT_RUNNING.to_string(),
                _ => e.to_string(),
            })),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launcher_ipc::{RequestDecoder, encode_reply, encode_request};
    use crate::temp_path::TempPath;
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
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < end => std::thread::sleep(Duration::from_millis(5)),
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
        assert_eq!(n.dnd(), Ok(false), "no file: off");
        for text in ["", "until 99\n", "sharing\n"] {
            std::fs::write(dir.join(DND_FILE), text).unwrap();
            assert_eq!(n.dnd(), Ok(true), "{text:?}");
        }
        std::fs::remove_file(dir.join(DND_FILE)).unwrap();
        assert_eq!(n.dnd(), Ok(false), "removed: off");
    }

    #[test]
    fn no_state_directory_reads_off() {
        let dir = TempPath::dir("dnd-nodir");
        let n = DaemonDnd::new(dir.join("missing"), dir.join("sock"));
        assert_eq!(n.dnd(), Ok(false));
        // A directory where the file should be is not the daemon's file.
        std::fs::create_dir(dir.join(DND_FILE)).unwrap();
        assert_eq!(dnd_in(&dir).dnd(), Ok(false));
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
}
