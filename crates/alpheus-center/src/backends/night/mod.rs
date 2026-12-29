//! The night light of `[auto]`, asked of the alpheus daemon: its state, and the switch.
//!
//! The gamma controls are the daemon's Wayland connection, so the state comes from its memory.
//! Never a tool.
//!
//! See: docs/features/control-center.md (Displays), docs/features/auto.md.

pub mod client;

use alpheus_common::launcher_ipc::verbs::night_set::NightSet;
use alpheus_common::wire::night::NightBody;

pub trait NightLight: Send + Sync {
    fn read(&self) -> Result<NightBody, String>;
    /// The quick row's switch, with its hold-until-the-next-transition rule.
    fn set(&self, to: NightSet) -> Result<(), String>;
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
