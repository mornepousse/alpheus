//! Airplane mode: the radios' soft-blocks read from rfkill, and the command that changes them.
//!
//! The soft-blocks come from the rfkill tree, and the panel's own
//! `rfkill block|unblock wlan bluetooth wwan` changes them.
//!
//! Never:
//! - write to the rfkill tree: it is read, the tool changes it;
//! - build a command line the quick panel does not (`quick_argv::airplane_argv` is the one place);
//! - run anything in a test: the fake executor answers (AGENTS.md).
//!
//! See: docs/features/control-center.md (Network), docs/features/quick-settings.md.

pub mod sys;

use alpheus_common::backends::result::BResult;
use alpheus_common::radios::rfkill::airplane::Airplane;

pub trait AirplaneMode: Send + Sync {
    /// The switch's state; `None` hides the row (`[quick] airplane = false`, or no radio to switch).
    fn read(&self) -> BResult<Option<Airplane>>;
    /// Blocks (`true`) or unblocks the three radio types.
    fn set(&self, block: bool) -> BResult<()>;
}

/// Test helpers, shared with the control center's tests.
#[cfg(any(test, feature = "testing"))]
#[doc(hidden)]
pub mod testing {
    use super::*;
    use std::sync::Mutex;

    /// An airplane switch held in memory; `sets` records each change asked.
    pub struct FakeAirplane {
        pub state: Mutex<BResult<Option<Airplane>>>,
        pub sets: Mutex<Vec<bool>>,
    }

    impl FakeAirplane {
        pub fn new(state: Option<Airplane>) -> Self {
            FakeAirplane { state: Mutex::new(Ok(state)), sets: Mutex::new(Vec::new()) }
        }
    }

    impl AirplaneMode for FakeAirplane {
        fn read(&self) -> BResult<Option<Airplane>> {
            self.state.lock().unwrap().clone()
        }
        fn set(&self, block: bool) -> BResult<()> {
            self.sets.lock().unwrap().push(block);
            Ok(())
        }
    }
}
