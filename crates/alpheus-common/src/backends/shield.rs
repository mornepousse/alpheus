//! Shield, asked of the alpheus daemon: the blocked devices it last listed, the switch, and
//! allowing one device by the id of that listing. Never `usbguard` itself.
//!
//! See: docs/features/control-center.md (Network), docs/features/shield.md.

use super::daemon::{self, UNEXPECTED};
use crate::launcher_ipc::{Reply, Request, ShieldVerb};
use crate::wire::shield::{ShieldBody, decode};
use std::path::PathBuf;

pub trait Shield: Send + Sync {
    /// Shield's state and, while on, the blocked devices.
    fn devices(&self) -> Result<ShieldBody, String>;
    /// The panel's switch (`shield toggle`).
    fn toggle(&self) -> Result<(), String>;
    /// Allows the device of that id in the daemon's last listing.
    fn allow(&self, id: u32) -> Result<(), String>;
}

/// The client of the daemon's `shield` verbs.
pub struct DaemonShield {
    socket: PathBuf,
}

impl DaemonShield {
    pub fn new(socket: PathBuf) -> Self {
        DaemonShield { socket }
    }
}

impl Shield for DaemonShield {
    fn devices(&self) -> Result<ShieldBody, String> {
        match daemon::ask(&self.socket, &Request::ShieldDevices)? {
            Reply::ShieldDevices(body) => decode(&body).map_err(|e| format!("unreadable Shield state from the daemon: {e}")),
            _ => Err(UNEXPECTED.into()),
        }
    }

    fn toggle(&self) -> Result<(), String> {
        daemon::done(&self.socket, &Request::Shield(ShieldVerb::Toggle))
    }

    fn allow(&self, id: u32) -> Result<(), String> {
        daemon::done(&self.socket, &Request::ShieldAllowId(id))
    }
}

/// Test helpers, shared with the control center's tests.
#[cfg(any(test, feature = "testing"))]
#[doc(hidden)]
pub mod testing {
    use super::*;
    use std::sync::Mutex;

    /// A Shield that answers `body` and notes what it was asked.
    pub struct FakeShield {
        pub body: Mutex<Result<ShieldBody, String>>,
        pub toggled: Mutex<u32>,
        pub allowed: Mutex<Vec<u32>>,
    }

    impl FakeShield {
        pub fn new(body: Result<ShieldBody, String>) -> Self {
            FakeShield { body: Mutex::new(body), toggled: Mutex::new(0), allowed: Mutex::new(Vec::new()) }
        }
    }

    impl Shield for FakeShield {
        fn devices(&self) -> Result<ShieldBody, String> {
            self.body.lock().unwrap().clone()
        }

        fn toggle(&self) -> Result<(), String> {
            *self.toggled.lock().unwrap() += 1;
            Ok(())
        }

        fn allow(&self, id: u32) -> Result<(), String> {
            self.allowed.lock().unwrap().push(id);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backends::daemon::{NOT_RUNNING, OLDER, serve};
    use crate::temp_path::TempPath;
    use crate::wire::shield::{BlockedDevice, encode};

    fn listed() -> ShieldBody {
        ShieldBody::Listed(vec![BlockedDevice { id: 7, vid_pid: "1234:abcd".into(), name: "Example Mouse".into() }])
    }

    #[test]
    fn shield_decodes_the_daemon_body() {
        let dir = TempPath::dir("shield-read");
        let (socket, h) = serve(&dir, Reply::ShieldDevices(encode(&listed())));
        assert_eq!(DaemonShield::new(socket).devices(), Ok(listed()));
        assert_eq!(h.join().unwrap(), Request::ShieldDevices);
    }

    #[test]
    fn shield_sends_the_exact_request() {
        let dir = TempPath::dir("shield-ask");
        let (socket, h) = serve(&dir, Reply::Done);
        assert_eq!(DaemonShield::new(socket).allow(7), Ok(()));
        assert_eq!(h.join().unwrap(), Request::ShieldAllowId(7));
        let (socket, h) = serve(&dir, Reply::Done);
        assert_eq!(DaemonShield::new(socket).toggle(), Ok(()));
        assert_eq!(h.join().unwrap(), Request::Shield(ShieldVerb::Toggle));
    }

    #[test]
    fn an_older_daemon_reads_as_older() {
        let dir = TempPath::dir("shield-older");
        let (socket, h) = serve(&dir, Reply::Error("malformed request: unknown shield word \"devices\"".into()));
        assert_eq!(DaemonShield::new(socket).devices(), Err(OLDER.to_string()));
        h.join().unwrap();
        let (socket, h) = serve(&dir, Reply::Error("malformed request: unknown request \"shield\"".into()));
        assert_eq!(DaemonShield::new(socket).allow(3), Err(OLDER.to_string()));
        h.join().unwrap();
        let (socket, h) = serve(&dir, Reply::Error("not yet".into()));
        assert_eq!(DaemonShield::new(socket).devices(), Err("not yet".to_string()));
        h.join().unwrap();
    }

    #[test]
    fn no_daemon_reads_as_not_running() {
        let dir = TempPath::dir("shield-absent");
        let s = DaemonShield::new(dir.join("alpheus-launcher.sock"));
        assert_eq!(s.devices(), Err(NOT_RUNNING.to_string()));
        assert_eq!(s.allow(1), Err(NOT_RUNNING.to_string()));
    }

    #[test]
    fn an_unreadable_body_is_unexpected() {
        let dir = TempPath::dir("shield-bad");
        let (socket, h) = serve(&dir, Reply::ShieldDevices("listed 1\n".into()));
        let e = DaemonShield::new(socket).devices().unwrap_err();
        assert!(e.starts_with("unreadable Shield state from the daemon"), "{e}");
        h.join().unwrap();
    }
}
