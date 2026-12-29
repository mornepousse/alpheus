//! `Authenticator`, what an authentication child runs.

use crate::auth::verdict::Verdict;

/// What the child runs: `fake::Fake` in tests, `pam::Pam` in the locker.
pub trait Authenticator {
    fn check(&mut self, password: &[u8]) -> Verdict;
}
