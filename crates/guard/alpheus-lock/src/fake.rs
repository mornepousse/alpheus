//! The test authenticator: accepts `FAKE_PASSWORD` only, and pauses on a wrong one like
//! PAM's own failure delay. In unit tests and behind `fake-auth` (the `alpheus-lock-fake` binary of
//! the headless tests); never in the production binary.

use crate::auth::authenticator::Authenticator;
use crate::auth::verdict::Verdict;
use std::time::Duration;

pub const FAKE_PASSWORD: &str = "plover-Xyzzy-42";
pub const FAKE_DELAY: Duration = Duration::from_millis(300);
/// A right password on a refused account (PAM's acct_mgmt failing), with the system's message.
pub const FAKE_EXPIRED: &str = "plover-Expired-42";
pub const FAKE_EXPIRED_MESSAGE: &str = "Your account has expired; please contact your system administrator.";
/// A check that never answers (a PAM module hung on a device): the deadline's test.
pub const FAKE_HANG: &str = "plover-Hang-42";

/// The fake binary's shorter check deadline, in milliseconds: the headless test of a hung check
/// runs in seconds, not 30 s. Read only behind `fake-auth` (lib.rs); production keeps 30 s.
pub const DEADLINE_ENV: &str = "ALPHEUS_LOCK_FAKE_DEADLINE_MS";

pub struct Fake;

/// `DEADLINE_ENV`, if set to a number.
pub fn deadline() -> Option<Duration> {
    std::env::var(DEADLINE_ENV).ok()?.parse().ok().map(Duration::from_millis)
}

impl Authenticator for Fake {
    fn check(&mut self, password: &[u8]) -> Verdict {
        if password == FAKE_PASSWORD.as_bytes() {
            Verdict::Ok
        } else if password == FAKE_EXPIRED.as_bytes() {
            Verdict::AccountRefused(FAKE_EXPIRED_MESSAGE.into())
        } else if password == FAKE_HANG.as_bytes() {
            loop {
                std::thread::sleep(Duration::from_secs(3600));
            }
        } else {
            std::thread::sleep(FAKE_DELAY);
            Verdict::Fail
        }
    }
}
