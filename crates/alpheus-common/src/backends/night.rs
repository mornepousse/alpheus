//! The night light of `[auto]`, asked of the alpheus daemon (the gamma controls are its Wayland
//! connection): its state from memory, and the switch. Never a tool.
//!
//! See: docs/features/control-center.md (Displays), docs/features/auto.md.

use super::daemon::{self, UNEXPECTED};
use crate::launcher_ipc::{NightSet, Reply, Request};
use crate::wire::night::{NightBody, decode};
use std::path::PathBuf;

pub trait NightLight: Send + Sync {
    fn read(&self) -> Result<NightBody, String>;
    /// The quick row's switch, with its hold-until-the-next-transition rule.
    fn set(&self, to: NightSet) -> Result<(), String>;
}

/// The client of the daemon's `night-light` verbs.
pub struct DaemonNightLight {
    socket: PathBuf,
}

impl DaemonNightLight {
    pub fn new(socket: PathBuf) -> Self {
        DaemonNightLight { socket }
    }
}

impl NightLight for DaemonNightLight {
    fn read(&self) -> Result<NightBody, String> {
        match daemon::ask(&self.socket, &Request::NightLight)? {
            Reply::NightLight(body) => decode(&body).map_err(|e| format!("unreadable night light state from the daemon: {e}")),
            _ => Err(UNEXPECTED.into()),
        }
    }

    fn set(&self, to: NightSet) -> Result<(), String> {
        daemon::done(&self.socket, &Request::NightLightSet(to))
    }
}

/// Test helpers, shared with the control center's tests.
#[cfg(any(test, feature = "testing"))]
#[doc(hidden)]
pub mod testing {
    use super::*;
    use std::sync::Mutex;

    /// A night light that answers `body` and notes what it was set to.
    pub struct FakeNightLight {
        pub body: Mutex<Result<NightBody, String>>,
        pub set_to: Mutex<Vec<NightSet>>,
    }

    impl FakeNightLight {
        pub fn new(body: Result<NightBody, String>) -> Self {
            FakeNightLight { body: Mutex::new(body), set_to: Mutex::new(Vec::new()) }
        }
    }

    impl NightLight for FakeNightLight {
        fn read(&self) -> Result<NightBody, String> {
            self.body.lock().unwrap().clone()
        }

        fn set(&self, to: NightSet) -> Result<(), String> {
            self.set_to.lock().unwrap().push(to);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backends::daemon::{NOT_RUNNING, OLDER, serve};
    use crate::temp_path::TempPath;
    use crate::wire::night::{NightState, encode};

    fn body() -> NightBody {
        NightBody::On { state: NightState::OnUntil(432), in_use: true }
    }

    #[test]
    fn night_light_decodes_the_daemon_body() {
        let dir = TempPath::dir("night-read");
        let (socket, h) = serve(&dir, Reply::NightLight(encode(&body())));
        assert_eq!(DaemonNightLight::new(socket).read(), Ok(body()));
        assert_eq!(h.join().unwrap(), Request::NightLight);
    }

    #[test]
    fn night_light_sends_the_exact_request() {
        let dir = TempPath::dir("night-set");
        for to in NightSet::ALL {
            let (socket, h) = serve(&dir, Reply::Done);
            assert_eq!(DaemonNightLight::new(socket).set(to), Ok(()));
            assert_eq!(h.join().unwrap(), Request::NightLightSet(to));
        }
    }

    #[test]
    fn an_older_daemon_reads_as_older() {
        let dir = TempPath::dir("night-older");
        let (socket, h) = serve(&dir, Reply::Error("malformed request: unknown request \"night-light\"".into()));
        assert_eq!(DaemonNightLight::new(socket).read(), Err(OLDER.to_string()));
        h.join().unwrap();
        let (socket, h) = serve(&dir, Reply::Error("not yet".into()));
        assert_eq!(DaemonNightLight::new(socket).set(NightSet::On), Err("not yet".to_string()));
        h.join().unwrap();
    }

    #[test]
    fn no_daemon_reads_as_not_running() {
        let dir = TempPath::dir("night-absent");
        let n = DaemonNightLight::new(dir.join("alpheus-launcher.sock"));
        assert_eq!(n.read(), Err(NOT_RUNNING.to_string()));
        assert_eq!(n.set(NightSet::Off), Err(NOT_RUNNING.to_string()));
    }

    #[test]
    fn an_unreadable_body_is_unexpected() {
        let dir = TempPath::dir("night-bad");
        let (socket, h) = serve(&dir, Reply::NightLight("on-until 24:00\nin-use no\n".into()));
        let e = DaemonNightLight::new(socket).read().unwrap_err();
        assert!(e.starts_with("unreadable night light state from the daemon"), "{e}");
        h.join().unwrap();
    }
}
