//! The battery's charge limit, asked of the alpheus daemon (UPower is the daemon's connection):
//! the last reading from its memory, and the one-shot full charge. Never a tool, never D-Bus.
//!
//! See: docs/features/control-center.md (Power), docs/features/power.md.

use super::daemon::{self, UNEXPECTED};
use crate::launcher_ipc::{Reply, Request};
use crate::wire::battery::{BatteryBody, decode};
use std::path::PathBuf;

pub trait BatteryLimit: Send + Sync {
    /// The daemon's last reading.
    fn read(&self) -> Result<BatteryBody, String>;
    /// Charge to 100 % once (`full`), or end that (`keep`): the panel's own rules decide.
    fn ask(&self, full: bool) -> Result<(), String>;
}

/// The client of the daemon's `battery` verbs.
pub struct DaemonBattery {
    socket: PathBuf,
}

impl DaemonBattery {
    pub fn new(socket: PathBuf) -> Self {
        DaemonBattery { socket }
    }
}

impl BatteryLimit for DaemonBattery {
    fn read(&self) -> Result<BatteryBody, String> {
        match daemon::ask(&self.socket, &Request::Battery)? {
            Reply::Battery(body) => decode(&body).map_err(|e| format!("unreadable battery state from the daemon: {e}")),
            _ => Err(UNEXPECTED.into()),
        }
    }

    fn ask(&self, full: bool) -> Result<(), String> {
        daemon::done(&self.socket, &Request::BatteryAsk(full))
    }
}

/// Test helpers, shared with the control center's tests.
#[cfg(any(test, feature = "testing"))]
#[doc(hidden)]
pub mod testing {
    use super::*;
    use std::sync::Mutex;

    /// A battery that answers `body` and notes what it was asked.
    pub struct FakeBattery {
        pub body: Mutex<Result<BatteryBody, String>>,
        pub asked: Mutex<Vec<bool>>,
    }

    impl FakeBattery {
        pub fn new(body: Result<BatteryBody, String>) -> Self {
            FakeBattery { body: Mutex::new(body), asked: Mutex::new(Vec::new()) }
        }
    }

    impl BatteryLimit for FakeBattery {
        fn read(&self) -> Result<BatteryBody, String> {
            self.body.lock().unwrap().clone()
        }

        fn ask(&self, full: bool) -> Result<(), String> {
            self.asked.lock().unwrap().push(full);
            Ok(())
        }
    }
}
