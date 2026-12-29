//! The battery's charge limit and one-shot full charge, asked of the alpheus daemon.
//!
//! UPower is the daemon's connection: the last reading comes from its memory.
//! Never a tool, never D-Bus.
//!
//! See: docs/features/control-center.md (Power), docs/features/power.md.

pub mod client;

use alpheus_common::wire::battery::BatteryBody;

pub trait BatteryLimit: Send + Sync {
    /// The daemon's last reading.
    fn read(&self) -> Result<BatteryBody, String>;
    /// Charge to 100 % once (`full`), or end that (`keep`): the panel's own rules decide.
    fn ask(&self, full: bool) -> Result<(), String>;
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
