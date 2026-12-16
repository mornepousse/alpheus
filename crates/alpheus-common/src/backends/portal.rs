//! The captive portal's `Log in…`, asked of the alpheus daemon: it opens the page as the bubble's
//! click does. The control center never builds the check URI itself.
//!
//! See: docs/features/control-center.md (Network).

use super::daemon;
use crate::launcher_ipc::Request;
use std::path::PathBuf;

pub trait Portal: Send + Sync {
    fn login(&self) -> Result<(), String>;
}

/// The client of the daemon's `portal login` verb.
pub struct DaemonPortal {
    socket: PathBuf,
}

impl DaemonPortal {
    pub fn new(socket: PathBuf) -> Self {
        DaemonPortal { socket }
    }
}

impl Portal for DaemonPortal {
    fn login(&self) -> Result<(), String> {
        daemon::done(&self.socket, &Request::PortalLogin)
    }
}

/// Test helpers, shared with the control center's tests.
#[cfg(any(test, feature = "testing"))]
#[doc(hidden)]
pub mod testing {
    use super::*;
    use std::sync::Mutex;

    /// A portal that counts the logins asked.
    #[derive(Default)]
    pub struct FakePortal {
        pub logins: Mutex<u32>,
    }

    impl Portal for FakePortal {
        fn login(&self) -> Result<(), String> {
            *self.logins.lock().unwrap() += 1;
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backends::daemon::{NOT_RUNNING, OLDER, UNEXPECTED, serve};
    use crate::launcher_ipc::Reply;
    use crate::temp_path::TempPath;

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
}
