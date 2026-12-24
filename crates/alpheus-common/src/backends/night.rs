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
