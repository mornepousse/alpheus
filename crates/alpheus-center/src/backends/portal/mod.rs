//! The captive portal's `Log in…`, asked of the alpheus daemon: it opens the page as the bubble's
//! click does. The control center never builds the check URI itself.
//!
//! See: docs/features/control-center.md (Network).

pub mod client;

pub trait Portal: Send + Sync {
    fn login(&self) -> Result<(), String>;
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
