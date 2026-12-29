//! Shield, asked of the alpheus daemon: its blocked devices, the switch, and allowing one.
//!
//! The devices are the ones the daemon last listed; one is allowed by the id of that listing.
//! Never `usbguard` itself.
//!
//! See: docs/features/control-center.md (Network), docs/features/shield.md.

pub mod client;

use alpheus_common::wire::shield::ShieldBody;

pub trait Shield: Send + Sync {
    /// Shield's state and, while on, the blocked devices.
    fn devices(&self) -> Result<ShieldBody, String>;
    /// The panel's switch (`shield toggle`).
    fn toggle(&self) -> Result<(), String>;
    /// Allows the device of that id in the daemon's last listing.
    fn allow(&self, id: u32) -> Result<(), String>;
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
